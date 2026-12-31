mod db;

use std::net::SocketAddr;
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

use axum::{
    extract::{Query, State},
    http::{
        header::{COOKIE, SET_COOKIE},
        HeaderMap, HeaderValue, StatusCode,
    },
    response::{IntoResponse, Response},
    routing::{get, post, put},
    Json, Router,
};
use keybr_core::{
    lesson::{GuidedLesson, GuidedSettings},
    phonetic::PhoneticModel,
    result::{daily_stats, day_key_from_ms, AccuracyStreaks, KeyStatsMap, ResultRecord, SummaryStats},
    Keyboard, LayoutId,
};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use tower_http::{
    compression::CompressionLayer,
    services::{ServeDir, ServeFile},
    trace::TraceLayer,
};
use tracing_subscriber::{layer::SubscriberExt, util::SubscriberInitExt};
use uuid::Uuid;

use crate::db::Database;

const PROFILE_COOKIE: &str = "keybr_pid";
const MODEL_EN: &[u8] = include_bytes!("../../../assets/model-en.data");
const WORDS_EN_JSON: &str = include_str!("../../../assets/words-en.json");

#[derive(Clone)]
struct AppState {
    db: Database,
    model: PhoneticModel,
    words: Vec<String>,
}

#[tokio::main]
async fn main() {
    tracing_subscriber::registry()
        .with(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| "keybr_server=info,tower_http=info".into()),
        )
        .with(tracing_subscriber::fmt::layer())
        .init();

    let db_path = std::env::var("DB_PATH").unwrap_or_else(|_| "keybr.db".to_string());
    let web_dir = PathBuf::from(std::env::var("WEB_DIR").unwrap_or_else(|_| "web".to_string()));
    let host = std::env::var("HOST").unwrap_or_else(|_| "127.0.0.1".to_string());
    let port: u16 = std::env::var("PORT")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(3000);

    let db = Database::open(&db_path).expect("failed to open SQLite database");
    let model = PhoneticModel::from_bytes(MODEL_EN).expect("invalid model-en.data");
    let words: Vec<String> = serde_json::from_str(WORDS_EN_JSON).expect("invalid words-en.json");

    let state = AppState { db, model, words };

    let spa_index = web_dir.join("index.html");
    let static_service = ServeDir::new(&web_dir).not_found_service(ServeFile::new(spa_index));

    let app = Router::new()
        .route("/api/health", get(health))
        .route("/api/bootstrap", get(bootstrap))
        .route("/api/settings", put(save_settings))
        .route("/api/results", get(list_results).post(post_results).delete(clear_results))
        .route("/api/import", post(import_results))
        .route("/api/profile", get(get_profile))
        .fallback_service(static_service)
        .layer(CompressionLayer::new())
        .layer(TraceLayer::new_for_http())
        .with_state(state);

    let addr: SocketAddr = format!("{}:{}", host, port)
        .parse()
        .expect("invalid listen address");
    tracing::info!("Listening on http://{}", addr);

    let listener = tokio::net::TcpListener::bind(addr)
        .await
        .expect("failed to bind TCP listener");
    axum::serve(listener, app)
        .with_graceful_shutdown(shutdown_signal())
        .await
        .expect("server error");
}

async fn shutdown_signal() {
    let _ = tokio::signal::ctrl_c().await;
    tracing::info!("Shutting down gracefully");
}

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as u64
}

fn extract_or_create_profile(headers: &HeaderMap, db: &Database) -> Result<(String, Option<HeaderValue>), (StatusCode, String)> {
    let existing = headers
        .get(COOKIE)
        .and_then(|v| v.to_str().ok())
        .and_then(|raw| {
            raw.split(';').find_map(|part| {
                let mut kv = part.trim().splitn(2, '=');
                let k = kv.next()?.trim();
                let v = kv.next()?.trim();
                if k == PROFILE_COOKIE && Uuid::parse_str(v).is_ok() {
                    Some(v.to_string())
                } else {
                    None
                }
            })
        });

    let ts = now_ms();
    match existing {
        Some(pid) => {
            db.ensure_profile(&pid, ts).map_err(internal_err)?;
            Ok((pid, None))
        }
        None => {
            let pid = Uuid::new_v4().to_string();
            db.ensure_profile(&pid, ts).map_err(internal_err)?;
            let cookie = format!(
                "{}={}; Path=/; Max-Age=315360000; HttpOnly; SameSite=Lax",
                PROFILE_COOKIE, pid
            );
            let hv = HeaderValue::from_str(&cookie).map_err(internal_err)?;
            Ok((pid, Some(hv)))
        }
    }
}

fn with_cookie(mut resp: Response, cookie: Option<HeaderValue>) -> Response {
    if let Some(c) = cookie {
        resp.headers_mut().insert(SET_COOKIE, c);
    }
    resp
}

fn internal_err<E: std::fmt::Display>(err: E) -> (StatusCode, String) {
    (StatusCode::INTERNAL_SERVER_ERROR, err.to_string())
}

async fn health() -> impl IntoResponse {
    Json(serde_json::json!({ "status": "ok" }))
}

#[derive(Serialize)]
struct BootstrapResponse {
    profile_id: String,
    settings: Option<Value>,
    results: Vec<ResultRecord>,
}

async fn bootstrap(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Response, (StatusCode, String)> {
    let (pid, cookie) = extract_or_create_profile(&headers, &state.db)?;
    let settings = state.db.get_settings(&pid).map_err(internal_err)?;
    let results = state.db.list_results(&pid).map_err(internal_err)?;
    let resp = Json(BootstrapResponse {
        profile_id: pid,
        settings,
        results,
    })
    .into_response();
    Ok(with_cookie(resp, cookie))
}

async fn save_settings(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(payload): Json<Value>,
) -> Result<Response, (StatusCode, String)> {
    let (pid, cookie) = extract_or_create_profile(&headers, &state.db)?;
    state
        .db
        .save_settings(&pid, &payload, now_ms())
        .map_err(internal_err)?;
    Ok(with_cookie(StatusCode::NO_CONTENT.into_response(), cookie))
}

async fn list_results(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Response, (StatusCode, String)> {
    let (pid, cookie) = extract_or_create_profile(&headers, &state.db)?;
    let results = state.db.list_results(&pid).map_err(internal_err)?;
    Ok(with_cookie(Json(results).into_response(), cookie))
}

async fn post_results(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(record): Json<ResultRecord>,
) -> Result<Response, (StatusCode, String)> {
    if !record.validate() {
        return Err((StatusCode::BAD_REQUEST, "invalid result record".to_string()));
    }
    let (pid, cookie) = extract_or_create_profile(&headers, &state.db)?;
    let inserted = state
        .db
        .insert_results(&pid, &[record])
        .map_err(internal_err)?;
    Ok(with_cookie(
        Json(serde_json::json!({ "inserted": inserted })).into_response(),
        cookie,
    ))
}

async fn import_results(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(records): Json<Vec<ResultRecord>>,
) -> Result<Response, (StatusCode, String)> {
    let (pid, cookie) = extract_or_create_profile(&headers, &state.db)?;
    let inserted = state
        .db
        .insert_results(&pid, &records)
        .map_err(internal_err)?;
    Ok(with_cookie(
        Json(serde_json::json!({ "inserted": inserted })).into_response(),
        cookie,
    ))
}

async fn clear_results(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Response, (StatusCode, String)> {
    let (pid, cookie) = extract_or_create_profile(&headers, &state.db)?;
    state.db.clear_results(&pid).map_err(internal_err)?;
    Ok(with_cookie(StatusCode::NO_CONTENT.into_response(), cookie))
}

#[derive(Deserialize)]
struct ProfileQuery {
    layout: Option<String>,
    target_speed_cpm: Option<f64>,
}

#[derive(Serialize)]
struct ProfileLessonPoint {
    index: usize,
    time_stamp_ms: u64,
    speed_cpm: f64,
    accuracy: f64,
    score: f64,
    length: usize,
}

#[derive(Serialize)]
struct ProfileResponse {
    all_time: SummaryStats,
    today: SummaryStats,
    streaks: AccuracyStreaks,
    daily: Vec<keybr_core::DailyStats>,
    key_stats: Vec<keybr_core::KeyStats>,
    lesson_keys: Vec<keybr_core::LessonKey>,
    keyboard_keys: Vec<keybr_core::KeyDef>,
    lessons: Vec<ProfileLessonPoint>,
}

async fn get_profile(
    State(state): State<AppState>,
    headers: HeaderMap,
    Query(q): Query<ProfileQuery>,
) -> Result<Response, (StatusCode, String)> {
    let (pid, cookie) = extract_or_create_profile(&headers, &state.db)?;
    let layout: LayoutId = q
        .layout
        .as_deref()
        .and_then(|s| serde_json::from_str(&format!("\"{}\"", s)).ok())
        .unwrap_or(LayoutId::EnUs);
    let target_speed_cpm = q.target_speed_cpm.unwrap_or(175.0).clamp(75.0, 750.0);

    let all_results = state.db.list_results(&pid).map_err(internal_err)?;
    let family = layout.family();
    let filtered: Vec<ResultRecord> = all_results
        .into_iter()
        .filter(|r| r.layout.family() == family && r.validate())
        .collect();

    let all_time = SummaryStats::from_results(&filtered);
    let today_key = day_key_from_ms(now_ms());
    let today_results: Vec<ResultRecord> = filtered
        .iter()
        .filter(|r| day_key_from_ms(r.time_stamp_ms) == today_key)
        .cloned()
        .collect();
    let today = SummaryStats::from_results(&today_results);
    let streaks = AccuracyStreaks::compute(&filtered);
    let daily = daily_stats(&filtered);

    let guided_settings = GuidedSettings {
        layout,
        target_speed_cpm,
        ..Default::default()
    };
    let guided = GuidedLesson::new(guided_settings, &state.model, &state.words);
    let letters = guided.ordered_letters();
    let key_stats_map = KeyStatsMap::build(&letters, &filtered);
    let lesson_keys = guided.update(&key_stats_map).keys;
    let key_stats = key_stats_map.iter().cloned().collect();
    let keyboard_keys = Keyboard::new(layout).keys;

    let lessons: Vec<ProfileLessonPoint> = filtered
        .iter()
        .enumerate()
        .map(|(i, r)| ProfileLessonPoint {
            index: i + 1,
            time_stamp_ms: r.time_stamp_ms,
            speed_cpm: r.speed_cpm(),
            accuracy: r.accuracy(),
            score: r.score(),
            length: r.length,
        })
        .collect();

    let resp = Json(ProfileResponse {
        all_time,
        today,
        streaks,
        daily,
        key_stats,
        lesson_keys,
        keyboard_keys,
        lessons,
    })
    .into_response();
    Ok(with_cookie(resp, cookie))
}

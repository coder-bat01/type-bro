use serde::{Deserialize, Serialize};
use wasm_bindgen::prelude::*;

use keybr_core::{
    keyboard::{KeyDef, Keyboard, LayoutId},
    lesson::{GuidedLesson, GuidedSettings, LearningRate, LessonKey},
    phonetic::PhoneticModel,
    rand::LcgRng,
    result::{
        daily_stats, day_key_from_ms, AccuracyStreaks, KeyStatsMap, ResultRecord, SpeedUnit,
        SummaryStats, TextType,
    },
    text_input::{make_stats, CharView, Feedback, TextInput, TextInputSettings},
    typing_test::{
        Distribution, TestDuration, TestLine, TestProgress, TestReport, TestSession, TestSource,
        TestWordStream,
    },
};

const MODEL_EN: &[u8] = include_bytes!("../../../assets/model-en.data");
const WORDS_EN_JSON: &str = include_str!("../../../assets/words-en.json");
const BOOK_ALICE: &str = include_str!("../../../assets/book-en-alice.txt");
const DIST_SPEED_JSON: &str = include_str!("../../../assets/dist_speed.json");
const DIST_ACC_JSON: &str = include_str!("../../../assets/dist_accuracy.json");

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct AppSettings {
    pub layout: LayoutId,
    pub speed_unit: SpeedUnit,
    pub target_speed_cpm: f64,
    pub length_factor: f64,
    pub natural_words: bool,
    pub keyboard_order: bool,
    pub alphabet_size: f64,
    pub recover_keys: bool,
    pub capitals: f64,
    pub punctuators: f64,
    pub repeat_words: usize,
    pub daily_goal_min: u64,
    pub stop_on_error: bool,
    pub forgive_errors: bool,
    pub space_skips_words: bool,
    pub show_key_colors: bool,
    pub show_pointers: bool,
    pub sound_enabled: bool,
    pub theme: String,
    pub font_family: String,
    pub caret_style: String,
    pub whitespace_style: String,
    pub text_scale: f64,
    pub keyboard_scale: f64,
    pub text_x: f64,
    pub text_y: f64,
    pub kb_x: f64,
    pub kb_y: f64,
    pub layout_swapped: bool,
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            layout: LayoutId::EnUs,
            speed_unit: SpeedUnit::Wpm,
            target_speed_cpm: 175.0,
            length_factor: 0.0,
            natural_words: true,
            keyboard_order: false,
            alphabet_size: 0.0,
            recover_keys: false,
            capitals: 0.0,
            punctuators: 0.0,
            repeat_words: 1,
            daily_goal_min: 30,
            stop_on_error: true,
            forgive_errors: true,
            space_skips_words: false,
            show_key_colors: true,
            show_pointers: true,
            sound_enabled: true,
            theme: "dark".to_string(),
            font_family: "ubuntu-mono".to_string(),
            caret_style: "underline".to_string(),
            whitespace_style: "bullet".to_string(),
            text_scale: 1.0,
            keyboard_scale: 1.0,
            text_x: 0.0,
            text_y: 0.0,
            kb_x: 0.0,
            kb_y: 0.0,
            layout_swapped: false,
        }
    }
}

impl AppSettings {
    fn to_guided(&self) -> GuidedSettings {
        GuidedSettings {
            layout: self.layout,
            target_speed_cpm: self.target_speed_cpm,
            length_factor: self.length_factor,
            natural_words: self.natural_words,
            keyboard_order: self.keyboard_order,
            alphabet_size: self.alphabet_size,
            recover_keys: self.recover_keys,
            capitals: self.capitals,
            punctuators: self.punctuators,
            repeat_words: self.repeat_words,
        }
    }

    fn to_text_input(&self) -> TextInputSettings {
        TextInputSettings {
            stop_on_error: self.stop_on_error,
            forgive_errors: self.forgive_errors,
            space_skips_words: self.space_skips_words,
        }
    }
}

#[derive(Serialize)]
struct PracticeSnapshot {
    settings: AppSettings,
    lesson_keys: Vec<LessonKey>,
    summary: SummaryStats,
    streaks: AccuracyStreaks,
    today_time_ms: u64,
    learning_rate: Option<LearningRate>,
    keyboard_keys: Vec<KeyDef>,
    next_combo: Option<keybr_core::keyboard::KeyCombo>,
    shift_combo_needed: bool,
    chars: Vec<CharView>,
    lesson_text: String,
    last_result: Option<ResultRecord>,
}

#[derive(Serialize)]
struct InputTick {
    feedback: Feedback,
    chars: Vec<CharView>,
    next_combo: Option<keybr_core::keyboard::KeyCombo>,
    shift_combo_needed: bool,
    completed: bool,
    new_result: Option<ResultRecord>,
    snapshot: Option<PracticeSnapshot>,
}

#[wasm_bindgen]
pub struct WasmPracticeEngine {
    model: PhoneticModel,
    words: Vec<String>,
    settings: AppSettings,
    results: Vec<ResultRecord>,
    rng: LcgRng,
    text_input: TextInput,
    lesson_keys: Vec<LessonKey>,
    keyboard: Keyboard,
    now_ms: u64,
}

#[wasm_bindgen]
impl WasmPracticeEngine {
    #[wasm_bindgen(constructor)]
    pub fn new(
        settings_json: &str,
        results_json: &str,
        seed: f64,
        now_ms: f64,
    ) -> Result<WasmPracticeEngine, JsValue> {
        let model = PhoneticModel::from_bytes(MODEL_EN)
            .map_err(|e| JsValue::from_str(&e.to_string()))?;
        let words: Vec<String> = serde_json::from_str(WORDS_EN_JSON)
            .map_err(|e| JsValue::from_str(&e.to_string()))?;
        let settings: AppSettings = serde_json::from_str(settings_json).unwrap_or_default();
        let results: Vec<ResultRecord> = serde_json::from_str(results_json).unwrap_or_default();
        let mut engine = WasmPracticeEngine {
            model,
            words,
            settings: settings.clone(),
            results,
            rng: LcgRng::new(seed as u64),
            text_input: TextInput::new("", settings.to_text_input()),
            lesson_keys: Vec::new(),
            keyboard: Keyboard::new(settings.layout),
            now_ms: now_ms as u64,
        };
        engine.rebuild_lesson(true);
        Ok(engine)
    }

    pub fn snapshot(&self) -> Result<JsValue, JsValue> {
        serde_wasm_bindgen::to_value(&self.build_snapshot(None))
            .map_err(|e| JsValue::from_str(&e.to_string()))
    }

    pub fn update_settings(&mut self, settings_json: &str) -> Result<JsValue, JsValue> {
        let parsed: AppSettings = serde_json::from_str(settings_json)
            .map_err(|e| JsValue::from_str(&e.to_string()))?;
        self.settings = parsed;
        self.keyboard = Keyboard::new(self.settings.layout);
        self.rebuild_lesson(true);
        self.snapshot()
    }

    pub fn set_results(&mut self, results_json: &str) -> Result<JsValue, JsValue> {
        self.results = serde_json::from_str(results_json).unwrap_or_default();
        self.rebuild_lesson(true);
        self.snapshot()
    }

    pub fn reset_lesson(&mut self) -> Result<JsValue, JsValue> {
        self.text_input.reset();
        self.snapshot()
    }

    pub fn skip_lesson(&mut self) -> Result<JsValue, JsValue> {
        self.rebuild_lesson(true);
        self.snapshot()
    }

    pub fn on_char(
        &mut self,
        time_stamp_ms: f64,
        ch: &str,
        time_to_type_ms: f64,
    ) -> Result<JsValue, JsValue> {
        let Some(first_char) = ch.chars().next() else {
            return Err(JsValue::from_str("empty character"));
        };
        let ts = time_stamp_ms as u64;
        self.now_ms = ts;
        let feedback = self
            .text_input
            .append_char(ts, first_char as u32, time_to_type_ms as u64);
        self.finish_tick(feedback, ts)
    }

    pub fn on_backspace(&mut self, clear_word: bool) -> Result<JsValue, JsValue> {
        let feedback = if clear_word {
            self.text_input.clear_word()
        } else {
            self.text_input.clear_char()
        };
        self.finish_tick(feedback, self.now_ms)
    }

    fn finish_tick(&mut self, feedback: Feedback, ts: u64) -> Result<JsValue, JsValue> {
        let completed = self.text_input.completed();
        let mut new_result: Option<ResultRecord> = None;
        let mut next_snapshot: Option<PracticeSnapshot> = None;

        if completed {
            let stats = make_stats(self.text_input.steps());
            let record = ResultRecord {
                layout: self.settings.layout,
                text_type: if self.settings.natural_words {
                    TextType::Generated
                } else {
                    TextType::Generated
                },
                time_stamp_ms: ts,
                length: stats.length,
                time_ms: stats.time_ms,
                errors: stats.errors,
                histogram: stats.histogram.samples,
            };
            if record.validate() {
                self.results.push(record.clone());
                new_result = Some(record.clone());
            }
            self.rebuild_lesson(true);
            next_snapshot = Some(self.build_snapshot(new_result.clone()));
        }

        let next_combo = self
            .text_input
            .next_expected()
            .and_then(|cp| self.keyboard.combo(cp));
        let shift_combo_needed = next_combo.map(|c| c.shift).unwrap_or(false);

        let tick = InputTick {
            feedback,
            chars: self.text_input.view(),
            next_combo,
            shift_combo_needed,
            completed,
            new_result,
            snapshot: next_snapshot,
        };
        serde_wasm_bindgen::to_value(&tick).map_err(|e| JsValue::from_str(&e.to_string()))
    }

    fn filtered_results(&self) -> Vec<ResultRecord> {
        let family = self.settings.layout.family();
        self.results
            .iter()
            .filter(|r| r.layout.family() == family && r.validate())
            .cloned()
            .collect()
    }

    fn rebuild_lesson(&mut self, regenerate_text: bool) {
        let guided = GuidedLesson::new(self.settings.to_guided(), &self.model, &self.words);
        let letters = guided.ordered_letters();
        let filtered = self.filtered_results();
        let key_stats_map = KeyStatsMap::build(&letters, &filtered);
        let lesson_keys = guided.update(&key_stats_map);

        if regenerate_text {
            let text = guided.generate(&lesson_keys, &mut self.rng);
            self.text_input = TextInput::new(text, self.settings.to_text_input());
        } else {
            self.text_input.settings = self.settings.to_text_input();
        }
        self.lesson_keys = lesson_keys.keys;
    }

    fn build_snapshot(&self, last_result: Option<ResultRecord>) -> PracticeSnapshot {
        let filtered = self.filtered_results();
        let summary = SummaryStats::from_results(&filtered);
        let streaks = AccuracyStreaks::compute(&filtered);

        let today_key = day_key_from_ms(self.now_ms);
        let today_time_ms = daily_stats(&filtered)
            .into_iter()
            .find(|d| d.date_key == today_key)
            .map(|d| d.time_ms)
            .unwrap_or(0);

        let guided = GuidedLesson::new(self.settings.to_guided(), &self.model, &self.words);
        let letters = guided.ordered_letters();
        let key_stats_map = KeyStatsMap::build(&letters, &filtered);
        let focused_cp = self
            .lesson_keys
            .iter()
            .find(|k| k.is_focused)
            .map(|k| k.letter.code_point);
        let learning_rate = focused_cp
            .and_then(|cp| key_stats_map.get(cp))
            .and_then(|ks| LearningRate::compute(&ks.samples, self.settings.target_speed_cpm));

        let next_combo = self
            .text_input
            .next_expected()
            .and_then(|cp| self.keyboard.combo(cp));
        let shift_combo_needed = next_combo.map(|c| c.shift).unwrap_or(false);

        PracticeSnapshot {
            settings: self.settings.clone(),
            lesson_keys: self.lesson_keys.clone(),
            summary,
            streaks,
            today_time_ms,
            learning_rate,
            keyboard_keys: self.keyboard.keys.clone(),
            next_combo,
            shift_combo_needed,
            chars: self.text_input.view(),
            lesson_text: self.text_input.text().to_string(),
            last_result,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct TestConfig {
    pub source: TestSource,
    pub duration: TestDuration,
    pub word_list_size: usize,
    pub book_paragraph: usize,
    pub text_input: TextInputSettings,
}

impl Default for TestConfig {
    fn default() -> Self {
        Self {
            source: TestSource::CommonWords,
            duration: TestDuration::Time(15_000),
            word_list_size: 1000,
            book_paragraph: 0,
            text_input: TextInputSettings::default(),
        }
    }
}

#[derive(Serialize)]
struct TestSnapshot {
    lines: Vec<TestLine>,
    active_line: usize,
    progress: TestProgress,
    completed: bool,
    report: Option<TestReport>,
}

#[wasm_bindgen]
pub struct WasmTypingTest {
    model: PhoneticModel,
    words: Vec<String>,
    speed_dist: Distribution,
    acc_dist: Distribution,
    config: TestConfig,
    session: TestSession,
    completed: bool,
}

#[wasm_bindgen]
impl WasmTypingTest {
    #[wasm_bindgen(constructor)]
    pub fn new(config_json: &str, seed: f64) -> Result<WasmTypingTest, JsValue> {
        let model = PhoneticModel::from_bytes(MODEL_EN)
            .map_err(|e| JsValue::from_str(&e.to_string()))?;
        let words: Vec<String> = serde_json::from_str(WORDS_EN_JSON)
            .map_err(|e| JsValue::from_str(&e.to_string()))?;
        let raw_speed: Vec<f64> = serde_json::from_str(DIST_SPEED_JSON)
            .map_err(|e| JsValue::from_str(&e.to_string()))?;
        let raw_acc: Vec<f64> = serde_json::from_str(DIST_ACC_JSON)
            .map_err(|e| JsValue::from_str(&e.to_string()))?;
        let speed_dist = Distribution::from_raw(&raw_speed, Some(150));
        let acc_dist = Distribution::from_raw(&raw_acc, None);
        let config: TestConfig = serde_json::from_str(config_json).unwrap_or_default();
        let session = build_session(&config, &model, &words, seed as u64);

        Ok(WasmTypingTest {
            model,
            words,
            speed_dist,
            acc_dist,
            config,
            session,
            completed: false,
        })
    }

    pub fn snapshot(&self) -> Result<JsValue, JsValue> {
        let (progress, _) = self.session.compute_progress();
        let report = if self.completed {
            Some(
                self.session
                    .build_report(Some(&self.speed_dist), Some(&self.acc_dist)),
            )
        } else {
            None
        };
        let snap = TestSnapshot {
            lines: self.session.lines(),
            active_line: self.session.active_line_index(),
            progress,
            completed: self.completed,
            report,
        };
        serde_wasm_bindgen::to_value(&snap).map_err(|e| JsValue::from_str(&e.to_string()))
    }

    pub fn reconfigure(&mut self, config_json: &str, seed: f64) -> Result<JsValue, JsValue> {
        let config: TestConfig = serde_json::from_str(config_json)
            .map_err(|e| JsValue::from_str(&e.to_string()))?;
        self.config = config;
        self.session = build_session(&self.config, &self.model, &self.words, seed as u64);
        self.completed = false;
        self.snapshot()
    }

    pub fn on_char(
        &mut self,
        time_stamp_ms: f64,
        ch: &str,
        time_to_type_ms: f64,
    ) -> Result<JsValue, JsValue> {
        if self.completed {
            return self.snapshot();
        }
        let Some(first_char) = ch.chars().next() else {
            return Err(JsValue::from_str("empty character"));
        };
        let (feedback, progress, completed) = self.session.append_char(
            time_stamp_ms as u64,
            first_char as u32,
            time_to_type_ms as u64,
        );
        self.completed = completed;
        let report = if completed {
            Some(
                self.session
                    .build_report(Some(&self.speed_dist), Some(&self.acc_dist)),
            )
        } else {
            None
        };
        #[derive(Serialize)]
        struct TestTick {
            feedback: Feedback,
            lines: Vec<TestLine>,
            active_line: usize,
            progress: TestProgress,
            completed: bool,
            report: Option<TestReport>,
        }
        let tick = TestTick {
            feedback,
            lines: self.session.lines(),
            active_line: self.session.active_line_index(),
            progress,
            completed,
            report,
        };
        serde_wasm_bindgen::to_value(&tick).map_err(|e| JsValue::from_str(&e.to_string()))
    }

    pub fn on_backspace(&mut self, clear_word: bool) -> Result<JsValue, JsValue> {
        if self.completed {
            return self.snapshot();
        }
        let feedback = if clear_word {
            self.session.clear_word()
        } else {
            self.session.clear_char()
        };
        let (progress, _) = self.session.compute_progress();
        #[derive(Serialize)]
        struct TestTick {
            feedback: Feedback,
            lines: Vec<TestLine>,
            active_line: usize,
            progress: TestProgress,
            completed: bool,
            report: Option<TestReport>,
        }
        let tick = TestTick {
            feedback,
            lines: self.session.lines(),
            active_line: self.session.active_line_index(),
            progress,
            completed: false,
            report: None,
        };
        serde_wasm_bindgen::to_value(&tick).map_err(|e| JsValue::from_str(&e.to_string()))
    }
}

fn build_session(
    config: &TestConfig,
    model: &PhoneticModel,
    words: &[String],
    seed: u64,
) -> TestSession {
    let mut rng = LcgRng::new(seed);
    let stream = match config.source {
        TestSource::CommonWords => TestWordStream::common_words(words, config.word_list_size, &mut rng),
        TestSource::PseudoWords => TestWordStream::pseudo_words(model, &mut rng),
        TestSource::Book => TestWordStream::book(BOOK_ALICE, config.book_paragraph),
    };
    TestSession::new(config.duration, config.text_input, stream)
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
    lesson_keys: Vec<LessonKey>,
    keyboard_keys: Vec<KeyDef>,
    lessons: Vec<ProfileLessonPoint>,
}

#[wasm_bindgen]
pub fn compute_profile(
    results_json: &str,
    layout_str: &str,
    target_speed_cpm: f64,
    now_ms: f64,
) -> Result<JsValue, JsValue> {
    let model = PhoneticModel::from_bytes(MODEL_EN)
        .map_err(|e| JsValue::from_str(&e.to_string()))?;
    let words: Vec<String> = serde_json::from_str(WORDS_EN_JSON)
        .map_err(|e| JsValue::from_str(&e.to_string()))?;
    let all_results: Vec<ResultRecord> = serde_json::from_str(results_json).unwrap_or_default();
    let layout: LayoutId =
        serde_json::from_str(&format!("\"{}\"", layout_str)).unwrap_or(LayoutId::EnUs);
    let target_cpm = target_speed_cpm.clamp(75.0, 750.0);

    let family = layout.family();
    let filtered: Vec<ResultRecord> = all_results
        .into_iter()
        .filter(|r| r.layout.family() == family && r.validate())
        .collect();

    let all_time = SummaryStats::from_results(&filtered);
    let today_key = day_key_from_ms(now_ms as u64);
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
        target_speed_cpm: target_cpm,
        ..Default::default()
    };
    let guided = GuidedLesson::new(guided_settings, &model, &words);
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

    let resp = ProfileResponse {
        all_time,
        today,
        streaks,
        daily,
        key_stats,
        lesson_keys,
        keyboard_keys,
        lessons,
    };
    serde_wasm_bindgen::to_value(&resp).map_err(|e| JsValue::from_str(&e.to_string()))
}

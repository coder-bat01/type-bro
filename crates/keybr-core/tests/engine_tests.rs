use keybr_core::{
    lesson::{GuidedLesson, GuidedSettings, LearningRate, Target},
    phonetic::{Filter, PhoneticModel},
    rand::LcgRng,
    result::{AccuracyStreaks, KeyStatsMap, ResultRecord, SummaryStats, TextType},
    text_input::{make_stats, Feedback, Histogram, Sample, Step, TextInput, TextInputSettings},
    typing_test::{Distribution, TestDuration, TestSession, TestWordStream},
    LayoutId,
};

const MODEL_EN: &[u8] = include_bytes!("../../../assets/model-en.data");
const WORDS_EN_JSON: &str = include_str!("../../../assets/words-en.json");
const BOOK_ALICE: &str = include_str!("../../../assets/book-en-alice.txt");
const DIST_SPEED_JSON: &str = include_str!("../../../assets/dist_speed.json");
const DIST_ACC_JSON: &str = include_str!("../../../assets/dist_accuracy.json");

#[test]
fn parses_phonetic_model_and_generates_filtered_words() {
    let model = PhoneticModel::from_bytes(MODEL_EN).expect("valid model-en.data");
    assert!(model.letters().len() >= 26);

    let allowed: Vec<u32> = "enitrs".chars().map(|c| c as u32).collect();
    let filter = Filter::new(allowed.clone(), Some('e' as u32));
    let mut rng = LcgRng::new(42);
    for _ in 0..20 {
        let word = model.next_word(&filter, &mut rng);
        assert!(!word.is_empty());
        assert!(word.chars().all(|c| allowed.contains(&(c as u32))));
        assert!(word.contains('e'));
    }
}

#[test]
fn guided_lesson_unlocks_new_letter_when_mastered() {
    let model = PhoneticModel::from_bytes(MODEL_EN).unwrap();
    let words: Vec<String> = serde_json::from_str(WORDS_EN_JSON).unwrap();
    let settings = GuidedSettings {
        target_speed_cpm: 175.0,
        ..Default::default()
    };
    let lesson = GuidedLesson::new(settings, &model, &words);
    let letters = lesson.ordered_letters();

    // Empty history -> starts with 6 letters, first letter focused.
    let empty_stats = KeyStatsMap::build(&letters, &[]);
    let initial = lesson.update(&empty_stats);
    assert_eq!(initial.included().len(), 6);
    assert!(initial.focused().is_some());

    // Simulate fast typing (< 342ms per char => > 175 CPM) for the first 6 letters.
    let samples: Vec<Sample> = letters[..6]
        .iter()
        .map(|l| Sample {
            code_point: l.code_point,
            hit_count: 15,
            miss_count: 0,
            time_to_type: 200, // 300 CPM -> confidence > 1.7
        })
        .collect();
    let result = ResultRecord {
        layout: LayoutId::EnUs,
        text_type: TextType::Generated,
        time_stamp_ms: 1_700_000_000_000,
        length: 90,
        time_ms: 18_000,
        errors: 0,
        histogram: samples,
    };
    assert!(result.validate());

    let stats_after = KeyStatsMap::build(&letters, &[result]);
    let next = lesson.update(&stats_after);
    assert_eq!(next.included().len(), 7);
    assert_eq!(
        next.focused().map(|k| k.letter.code_point),
        Some(letters[6].code_point)
    );
}

#[test]
fn text_input_stop_on_error_and_forgive_recovery() {
    let mut input = TextInput::new("abcd", TextInputSettings::default());
    assert_eq!(input.append_char(1000, 'a' as u32, 0), Feedback::Succeeded);
    assert_eq!(input.append_char(1200, 'x' as u32, 200), Feedback::Failed);
    // Typing 'b', 'c', 'd' recovers replaced/skipped? No, 'b' matches expected pos 1 directly when forgive_errors is true.
    assert_eq!(input.append_char(1400, 'b' as u32, 200), Feedback::Recovered);
    assert_eq!(input.append_char(1600, 'c' as u32, 200), Feedback::Succeeded);
    assert_eq!(input.append_char(1800, 'd' as u32, 200), Feedback::Succeeded);
    assert!(input.completed());

    let stats = make_stats(input.steps());
    assert_eq!(stats.length, 4);
    assert_eq!(stats.errors, 1);
    assert_eq!(stats.time_ms, 800);
}

#[test]
fn learning_rate_and_profile_metrics_work() {
    let target = Target::new(175.0);
    assert!(target.confidence(Some(300.0)).unwrap() > 1.0);

    let r1 = ResultRecord {
        layout: LayoutId::EnUs,
        text_type: TextType::Generated,
        time_stamp_ms: 1_700_000_000_000,
        length: 100,
        time_ms: 30_000,
        errors: 0,
        histogram: Histogram::from_steps(&[
            Step {
                time_stamp_ms: 1000,
                code_point: 'a' as u32,
                time_to_type_ms: 300,
                typo: false,
            },
            Step {
                time_stamp_ms: 1300,
                code_point: 'e' as u32,
                time_to_type_ms: 280,
                typo: false,
            },
            Step {
                time_stamp_ms: 1600,
                code_point: 't' as u32,
                time_to_type_ms: 320,
                typo: false,
            },
        ])
        .samples,
    };
    let summary = SummaryStats::from_results(&[r1.clone()]);
    assert_eq!(summary.count, 1);
    assert_eq!(summary.accuracy.avg, 1.0);

    let streaks = AccuracyStreaks::compute(&[r1]);
    assert_eq!(streaks.longest[0].length, 1);

    let model = PhoneticModel::from_bytes(MODEL_EN).unwrap();
    let letters = model.letters();
    let ks = KeyStatsMap::build(letters, &[]);
    assert!(LearningRate::compute(&ks.get('e' as u32).unwrap().samples, 175.0).is_none());
}

#[test]
fn typing_test_session_and_distributions() {
    let _model = PhoneticModel::from_bytes(MODEL_EN).unwrap();
    let words: Vec<String> = serde_json::from_str(WORDS_EN_JSON).unwrap();
    let mut rng = LcgRng::new(99);

    let stream = TestWordStream::common_words(&words, 200, &mut rng);
    let mut session = TestSession::new(
        TestDuration::Length(10),
        TextInputSettings::default(),
        stream,
    );
    assert_eq!(session.lines().len(), 5);

    let mut ts = 1000u64;
    for _ in 0..10 {
        let cp = session.next_expected().unwrap();
        let (_, _, done) = session.append_char(ts, cp, 200);
        ts += 200;
        if done {
            break;
        }
    }
    let raw_speed: Vec<f64> = serde_json::from_str(DIST_SPEED_JSON).unwrap();
    let raw_acc: Vec<f64> = serde_json::from_str(DIST_ACC_JSON).unwrap();
    let d_spd = Distribution::from_raw(&raw_speed, Some(150));
    let d_acc = Distribution::from_raw(&raw_acc, None);
    let report = session.build_report(Some(&d_spd), Some(&d_acc));
    assert_eq!(report.stats.length, 10);
    assert!(report.speed_percentile.is_some());
    assert!(report.accuracy_percentile.is_some());

    let book_stream = TestWordStream::book(BOOK_ALICE, 0);
    let book_session = TestSession::new(
        TestDuration::Time(15_000),
        TextInputSettings::default(),
        book_stream,
    );
    assert!(!book_session.lines()[0].text.is_empty());
}

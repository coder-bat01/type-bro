//! Core typing, phonetic Markov model, adaptive lesson, and analytics engine.

pub mod keyboard;
pub mod lesson;
pub mod phonetic;
pub mod rand;
pub mod result;
pub mod text_input;
pub mod typing_test;

pub use keyboard::{FingerZone, Hand, KeyDef, Keyboard, LayoutId, RowZone};
pub use lesson::{
    GuidedLesson, GuidedSettings, LearningRate, LessonKey, LessonKeys, Target,
};
pub use phonetic::{Filter, Letter, PhoneticError, PhoneticModel, TransitionTable};
pub use rand::LcgRng;
pub use result::{
    AccuracyStreaks, DailyStats, KeySample, KeyStats, KeyStatsMap, Metric,
    ResultRecord, SpeedUnit, Streak, SummaryStats, TextType,
};
pub use text_input::{
    CharAttr, CharView, Feedback, Histogram, Sample, Stats, Step, TextInput,
    TextInputSettings,
};
pub use typing_test::{
    Distribution, TestDuration, TestProgress, TestReport, TestSession, TestSource,
};

use serde::{Deserialize, Serialize};

use crate::phonetic::{Filter, PhoneticModel};
use crate::rand::LcgRng;
use crate::text_input::{
    compute_speed_cpm, make_stats, CharView, Feedback, Stats, Step, TextInput, TextInputSettings,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum TestSource {
    CommonWords,
    PseudoWords,
    Book,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", content = "value", rename_all = "lowercase")]
pub enum TestDuration {
    Time(u64),    // milliseconds (15_000, 30_000, 60_000)
    Length(usize), // characters (100, 500, 1000)
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct TestProgress {
    pub time_ms: u64,
    pub length: usize,
    pub progress: f64,
    pub speed_cpm: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TestLine {
    pub index: usize,
    pub text: String,
    pub chars: Vec<CharView>,
}

#[derive(Debug, Clone)]
pub struct TestWordStream {
    words: Vec<String>,
    cursor: usize,
    infinite_random: bool,
}

impl TestWordStream {
    pub fn common_words(word_list: &[String], top_n: usize, rng: &mut LcgRng) -> Self {
        let cap = top_n.clamp(10, word_list.len().max(10)).min(word_list.len());
        let mut pool: Vec<String> = word_list[..cap].to_vec();
        // Fisher-Yates shuffle chunks on demand; keep pool ready.
        let mut words = Vec::with_capacity(400);
        for _ in 0..400 {
            if let Some(w) = rng.sample(&pool) {
                words.push(w.clone());
            }
        }
        if words.is_empty() {
            pool.push("typing".to_string());
            words.push("typing".to_string());
        }
        Self {
            words,
            cursor: 0,
            infinite_random: true,
        }
    }

    pub fn pseudo_words(model: &PhoneticModel, rng: &mut LcgRng) -> Self {
        let filter = Filter::empty();
        let mut words = Vec::with_capacity(400);
        for _ in 0..400 {
            let w = model.next_word(&filter, rng);
            if !w.is_empty() {
                words.push(w);
            }
        }
        Self {
            words,
            cursor: 0,
            infinite_random: true,
        }
    }

    pub fn book(book_text: &str, paragraph_offset: usize) -> Self {
        let paragraphs: Vec<&str> = book_text
            .split("\n\n")
            .map(|p| p.trim())
            .filter(|p| !p.is_empty() && !p.starts_with('#'))
            .collect();
        let start = if paragraphs.is_empty() {
            0
        } else {
            paragraph_offset % paragraphs.len()
        };
        let mut words: Vec<String> = Vec::new();
        for p in paragraphs.iter().cycle().skip(start).take(30) {
            for token in p.split_whitespace() {
                let cleaned: String = token
                    .chars()
                    .map(|c| match c {
                        '“' | '”' => '"',
                        '‘' | '’' => '\'',
                        '—' | '–' => '-',
                        '_' => '\'',
                        _ => c,
                    })
                    .filter(|c| c.is_ascii() && !c.is_control())
                    .collect();
                if !cleaned.is_empty() {
                    words.push(cleaned);
                }
            }
        }
        if words.is_empty() {
            words.push("Alice".to_string());
        }
        Self {
            words,
            cursor: 0,
            infinite_random: false,
        }
    }

    fn next_word(&mut self) -> String {
        if self.words.is_empty() {
            return "test".to_string();
        }
        let idx = self.cursor % self.words.len();
        self.cursor += 1;
        if self.infinite_random && self.cursor >= self.words.len() {
            self.cursor = 0;
        }
        self.words[idx].clone()
    }
}

pub struct TestSession {
    pub duration: TestDuration,
    pub text_input_settings: TextInputSettings,
    pub num_lines: usize,
    pub num_cols: usize,
    stream: TestWordStream,
    lines: Vec<String>,
    active_line: usize,
    active_input: TextInput,
    steps: Vec<Step>,
    line_seq: usize,
    line_indices: Vec<usize>,
}

impl TestSession {
    pub fn new(
        duration: TestDuration,
        text_input_settings: TextInputSettings,
        stream: TestWordStream,
    ) -> Self {
        let mut session = Self {
            duration,
            text_input_settings,
            num_lines: 5,
            num_cols: 55,
            stream,
            lines: Vec::new(),
            active_line: 0,
            active_input: TextInput::new("", text_input_settings),
            steps: Vec::new(),
            line_seq: 0,
            line_indices: Vec::new(),
        };
        while session.lines.len() < session.num_lines {
            session.append_line();
        }
        session.set_active_line();
        session
    }

    pub fn lines(&self) -> Vec<TestLine> {
        self.lines
            .iter()
            .enumerate()
            .map(|(i, text)| {
                let chars = if i == self.active_line {
                    self.active_input.view()
                } else {
                    text.chars()
                        .map(|c| CharView {
                            code_point: c as u32,
                            ch: c.to_string(),
                            attr: crate::text_input::CharAttr::Normal,
                        })
                        .collect()
                };
                TestLine {
                    index: self.line_indices[i],
                    text: text.clone(),
                    chars,
                }
            })
            .collect()
    }

    pub fn active_line_index(&self) -> usize {
        self.active_line
    }

    pub fn next_expected(&self) -> Option<u32> {
        self.active_input.next_expected()
    }

    pub fn steps(&self) -> &[Step] {
        &self.steps
    }

    pub fn append_char(
        &mut self,
        time_stamp_ms: u64,
        code_point: u32,
        time_to_type_ms: u64,
    ) -> (Feedback, TestProgress, bool) {
        let prev_len = self.active_input.steps().len();
        let feedback = self
            .active_input
            .append_char(time_stamp_ms, code_point, time_to_type_ms);
        let new_steps = self.active_input.steps();
        if new_steps.len() > prev_len {
            self.steps.extend_from_slice(&new_steps[prev_len..]);
        }

        let (progress, completed) = self.compute_progress();
        if self.active_input.completed() {
            if self.active_line < self.lines.len().saturating_sub(3) {
                self.active_line += 1;
            } else {
                self.lines.remove(0);
                self.line_indices.remove(0);
                self.append_line();
            }
            self.set_active_line();
        }
        (feedback, progress, completed)
    }

    pub fn clear_char(&mut self) -> Feedback {
        self.active_input.clear_char()
    }

    pub fn clear_word(&mut self) -> Feedback {
        let prev_len = self.active_input.steps().len();
        let fb = self.active_input.clear_word();
        let new_len = self.active_input.steps().len();
        let removed = prev_len.saturating_sub(new_len);
        for _ in 0..removed {
            self.steps.pop();
        }
        fb
    }

    pub fn compute_progress(&self) -> (TestProgress, bool) {
        let len = self.steps.len();
        if len == 0 {
            return (TestProgress::default(), false);
        }
        let time_ms = self.steps[len - 1]
            .time_stamp_ms
            .saturating_sub(self.steps[0].time_stamp_ms);
        let speed_cpm = compute_speed_cpm(len, time_ms);
        let (progress, completed) = match self.duration {
            TestDuration::Time(limit_ms) => (
                time_ms as f64 / limit_ms.max(1) as f64,
                time_ms >= limit_ms,
            ),
            TestDuration::Length(limit_chars) => (
                len as f64 / limit_chars.max(1) as f64,
                len >= limit_chars,
            ),
        };
        (
            TestProgress {
                time_ms,
                length: len,
                progress: progress.clamp(0.0, 1.0),
                speed_cpm,
            },
            completed,
        )
    }

    pub fn build_report(
        &self,
        speed_dist: Option<&Distribution>,
        acc_dist: Option<&Distribution>,
    ) -> TestReport {
        let stats = make_stats(&self.steps);
        let speed_percentile = speed_dist.map(|d| d.cdf_at_f64(stats.speed_cpm));
        let accuracy_percentile = acc_dist.map(|d| {
            let idx = d.scale(stats.accuracy);
            d.cdf(idx)
        });
        let rolling_speed = compute_rolling_speed(&self.steps, 20);
        TestReport {
            stats,
            steps: self.steps.clone(),
            speed_percentile,
            accuracy_percentile,
            rolling_speed,
        }
    }

    fn append_line(&mut self) {
        let text = self.generate_line();
        self.line_seq += 1;
        self.lines.push(text);
        self.line_indices.push(self.line_seq);
    }

    fn set_active_line(&mut self) {
        let text = self.lines[self.active_line].clone();
        self.active_input = TextInput::new(text, self.text_input_settings);
    }

    fn generate_line(&mut self) -> String {
        let mut line = String::new();
        loop {
            let prev_cursor = self.stream.cursor;
            let word = self.stream.next_word();
            if !line.is_empty() && line.len() + word.len() + 1 > self.num_cols {
                self.stream.cursor = prev_cursor;
                break;
            }
            line.push_str(&word);
            line.push(' ');
        }
        line
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TestReport {
    pub stats: Stats,
    pub steps: Vec<Step>,
    pub speed_percentile: Option<f64>,
    pub accuracy_percentile: Option<f64>,
    pub rolling_speed: Vec<(f64, f64)>, // (elapsed_sec, cpm)
}

fn compute_rolling_speed(steps: &[Step], window: usize) -> Vec<(f64, f64)> {
    if steps.len() < 2 {
        return Vec::new();
    }
    let t0 = steps[0].time_stamp_ms;
    let mut out = Vec::new();
    for i in 1..steps.len() {
        let start = i.saturating_sub(window);
        let dt = steps[i]
            .time_stamp_ms
            .saturating_sub(steps[start].time_stamp_ms);
        let count = i - start;
        if dt > 0 {
            let cpm = compute_speed_cpm(count, dt);
            let elapsed_s = (steps[i].time_stamp_ms.saturating_sub(t0)) as f64 / 1000.0;
            out.push((elapsed_s, cpm));
        }
    }
    out
}

#[derive(Debug, Clone)]
pub struct Distribution {
    cdf: Vec<f64>,
}

impl Distribution {
    pub fn from_raw(raw: &[f64], bucket_count: Option<usize>) -> Self {
        let s = smooth(&smooth(&smooth(raw, 5), 5), 5);
        let samples = match bucket_count {
            Some(n) => bucketize(&s, n),
            None => s,
        };
        let total: f64 = samples.iter().sum();
        let mut cdf = Vec::with_capacity(samples.len());
        let mut running = 0.0;
        for &v in &samples {
            if total > 0.0 {
                running += v / total;
            }
            cdf.push(running);
        }
        Self { cdf }
    }

    pub fn cdf(&self, index: usize) -> f64 {
        if self.cdf.is_empty() {
            return 0.0;
        }
        self.cdf[index.min(self.cdf.len() - 1)]
    }

    pub fn cdf_at_f64(&self, val: f64) -> f64 {
        if val < 0.0 {
            return 0.0;
        }
        self.cdf(val.round() as usize)
    }

    pub fn scale(&self, unit_val: f64) -> usize {
        if self.cdf.is_empty() {
            return 0;
        }
        let idx = (unit_val * (self.cdf.len() - 1) as f64).round() as isize;
        idx.clamp(0, (self.cdf.len() - 1) as isize) as usize
    }
}

fn smooth(samples: &[f64], radius: usize) -> Vec<f64> {
    if samples.is_empty() {
        return Vec::new();
    }
    let mut out = Vec::with_capacity(samples.len());
    for i in 0..samples.len() {
        let lo = i.saturating_sub(radius);
        let hi = (i + radius + 1).min(samples.len());
        let sum: f64 = samples[lo..hi].iter().sum();
        out.push(sum / (hi - lo) as f64);
    }
    out
}

fn bucketize(samples: &[f64], target_len: usize) -> Vec<f64> {
    if samples.is_empty() || target_len == 0 {
        return Vec::new();
    }
    let step = samples.len() as f64 / target_len as f64;
    let mut out = Vec::with_capacity(target_len);
    for i in 0..target_len {
        let lo = (i as f64 * step).floor() as usize;
        let hi = (((i + 1) as f64 * step).ceil() as usize).min(samples.len());
        let count = (hi - lo).max(1);
        let sum: f64 = samples[lo..hi].iter().sum();
        out.push(sum / count as f64);
    }
    out
}

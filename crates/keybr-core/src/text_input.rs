use std::collections::BTreeMap;
use serde::{Deserialize, Serialize};

const RECOVER_BUFFER_LENGTH: usize = 3;
const GARBAGE_BUFFER_LENGTH: usize = 10;
const SPACE_CP: u32 = 0x0020;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Feedback {
    Succeeded,
    Recovered,
    Failed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum CharAttr {
    Normal,
    Cursor,
    Hit,
    Miss,
    Garbage,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CharView {
    pub code_point: u32,
    pub ch: String,
    pub attr: CharAttr,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Step {
    pub time_stamp_ms: u64,
    pub code_point: u32,
    pub time_to_type_ms: u64,
    pub typo: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Sample {
    pub code_point: u32,
    pub hit_count: usize,
    pub miss_count: usize,
    pub time_to_type: u64,
}

impl Sample {
    pub fn validate(&self) -> bool {
        if self.time_to_type > 0 {
            if self.time_to_type < 40 || self.time_to_type > 12_000 {
                return false;
            }
        }
        true
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Histogram {
    pub samples: Vec<Sample>,
}

impl Histogram {
    pub fn from_steps(steps: &[Step]) -> Self {
        let mut map: BTreeMap<u32, (usize, usize, u64, usize)> = BTreeMap::new();
        for s in steps {
            let entry = map.entry(s.code_point).or_insert((0, 0, 0, 0));
            entry.0 += 1;
            if s.typo {
                entry.1 += 1;
            } else if s.time_to_type_ms > 0 {
                entry.2 += s.time_to_type_ms;
                entry.3 += 1;
            }
        }
        let samples = map
            .into_iter()
            .map(|(code_point, (hit_count, miss_count, time, count))| Sample {
                code_point,
                hit_count,
                miss_count,
                time_to_type: if time > 0 && count > 0 {
                    (time as f64 / count as f64).round() as u64
                } else {
                    0
                },
            })
            .filter(|s| s.validate())
            .collect();
        Self { samples }
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Stats {
    pub time_ms: u64,
    pub speed_cpm: f64,
    pub length: usize,
    pub errors: usize,
    pub accuracy: f64,
    pub histogram: Histogram,
}

pub fn compute_speed_cpm(length: usize, time_ms: u64) -> f64 {
    if time_ms > 0 {
        (length as f64 / (time_ms as f64 / 1000.0)) * 60.0
    } else {
        0.0
    }
}

pub fn make_stats(steps: &[Step]) -> Stats {
    if steps.len() >= 2 {
        let started_at = steps[0].time_stamp_ms;
        let ended_at = steps[steps.len() - 1].time_stamp_ms;
        let length = steps.len();
        let time_ms = ended_at.saturating_sub(started_at);
        let speed_cpm = compute_speed_cpm(length, time_ms);
        let errors = steps.iter().filter(|s| s.typo).count();
        let accuracy = (length.saturating_sub(errors)) as f64 / length as f64;
        Stats {
            time_ms,
            speed_cpm,
            length,
            errors,
            accuracy,
            histogram: Histogram::from_steps(&steps[1..]),
        }
    } else {
        Stats::default()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct TextInputSettings {
    pub stop_on_error: bool,
    pub forgive_errors: bool,
    pub space_skips_words: bool,
}

impl Default for TextInputSettings {
    fn default() -> Self {
        Self {
            stop_on_error: true,
            forgive_errors: true,
            space_skips_words: false,
        }
    }
}

#[derive(Debug, Clone)]
pub struct TextInput {
    text: String,
    chars: Vec<u32>,
    pub settings: TextInputSettings,
    steps: Vec<Step>,
    garbage: Vec<Step>,
    typo: bool,
}

impl TextInput {
    pub fn new(text: impl Into<String>, settings: TextInputSettings) -> Self {
        let text = text.into();
        let chars: Vec<u32> = text.chars().map(|c| c as u32).collect();
        Self {
            text,
            chars,
            settings,
            steps: Vec::new(),
            garbage: Vec::new(),
            typo: false,
        }
    }

    pub fn text(&self) -> &str {
        &self.text
    }

    pub fn reset(&mut self) {
        self.steps.clear();
        self.garbage.clear();
        self.typo = false;
    }

    pub fn len(&self) -> usize {
        self.chars.len()
    }

    pub fn is_empty(&self) -> bool {
        self.chars.is_empty()
    }

    pub fn pos(&self) -> usize {
        self.steps.len()
    }

    pub fn completed(&self) -> bool {
        self.pos() == self.len()
    }

    pub fn steps(&self) -> &[Step] {
        &self.steps
    }

    pub fn remaining(&self) -> &[u32] {
        &self.chars[self.pos()..]
    }

    pub fn next_expected(&self) -> Option<u32> {
        self.chars.get(self.pos()).copied()
    }

    pub fn view(&self) -> Vec<CharView> {
        let mut out = Vec::with_capacity(self.chars.len() + self.garbage.len());
        for s in &self.steps {
            out.push(CharView {
                code_point: s.code_point,
                ch: char_str(s.code_point),
                attr: if s.typo { CharAttr::Miss } else { CharAttr::Hit },
            });
        }
        if !self.settings.stop_on_error {
            for g in &self.garbage {
                out.push(CharView {
                    code_point: g.code_point,
                    ch: char_str(g.code_point),
                    attr: CharAttr::Garbage,
                });
            }
        }
        let rem = self.remaining();
        if let Some((&head, tail)) = rem.split_first() {
            out.push(CharView {
                code_point: head,
                ch: char_str(head),
                attr: CharAttr::Cursor,
            });
            for &cp in tail {
                out.push(CharView {
                    code_point: cp,
                    ch: char_str(cp),
                    attr: CharAttr::Normal,
                });
            }
        }
        out
    }

    pub fn clear_char(&mut self) -> Feedback {
        self.garbage.pop();
        self.typo = true;
        Feedback::Succeeded
    }

    pub fn clear_word(&mut self) -> Feedback {
        self.garbage.clear();
        while self.pos() > 0 && self.chars[self.pos() - 1] != SPACE_CP {
            self.steps.pop();
        }
        self.typo = true;
        Feedback::Succeeded
    }

    pub fn append_char(&mut self, time_stamp_ms: u64, code_point: u32, time_to_type_ms: u64) -> Feedback {
        if self.completed() {
            return Feedback::Failed;
        }
        let expected = self.chars[self.pos()];

        if expected != SPACE_CP && code_point == SPACE_CP {
            if self.settings.space_skips_words
                && ((self.pos() > 0 && self.chars[self.pos() - 1] != SPACE_CP) || self.typo)
            {
                self.skip_word(time_stamp_ms);
                return Feedback::Recovered;
            }
            if self.garbage.is_empty() && !self.typo {
                return Feedback::Succeeded;
            }
        }

        if (expected == code_point || normalize_cp(expected) == code_point)
            && (self.settings.forgive_errors || self.garbage.is_empty())
        {
            let typo = self.typo;
            self.steps.push(Step {
                time_stamp_ms,
                code_point: expected,
                time_to_type_ms,
                typo,
            });
            self.garbage.clear();
            self.typo = false;
            return if typo {
                Feedback::Recovered
            } else {
                Feedback::Succeeded
            };
        }

        self.typo = true;
        if !self.settings.stop_on_error || self.settings.forgive_errors {
            if self.garbage.len() < GARBAGE_BUFFER_LENGTH {
                self.garbage.push(Step {
                    time_stamp_ms,
                    code_point,
                    time_to_type_ms,
                    typo: false,
                });
            }
        }

        if self.settings.forgive_errors
            && (self.handle_replaced_character() || self.handle_skipped_character())
        {
            Feedback::Recovered
        } else {
            Feedback::Failed
        }
    }

    fn skip_word(&mut self, time_stamp_ms: u64) {
        while self.pos() < self.len() && self.chars[self.pos()] != SPACE_CP {
            let cp = self.chars[self.pos()];
            self.steps.push(Step {
                time_stamp_ms,
                code_point: cp,
                time_to_type_ms: 0,
                typo: true,
            });
        }
        if self.pos() < self.len() && self.chars[self.pos()] == SPACE_CP {
            self.steps.push(Step {
                time_stamp_ms,
                code_point: SPACE_CP,
                time_to_type_ms: 0,
                typo: false,
            });
        }
        self.garbage.clear();
        self.typo = false;
    }

    fn handle_replaced_character(&mut self) -> bool {
        let pos = self.pos();
        if pos + RECOVER_BUFFER_LENGTH + 1 > self.len()
            || self.garbage.len() < RECOVER_BUFFER_LENGTH + 1
        {
            return false;
        }
        for i in 0..RECOVER_BUFFER_LENGTH {
            if self.chars[pos + i + 1] != self.garbage[i + 1].code_point {
                return false;
            }
        }
        let first_ts = self.garbage[0].time_stamp_ms;
        self.steps.push(Step {
            time_stamp_ms: first_ts,
            code_point: self.chars[pos],
            time_to_type_ms: 0,
            typo: true,
        });
        let rest: Vec<Step> = self.garbage.iter().skip(1).copied().collect();
        for s in rest {
            let expected = self.chars[self.pos()];
            self.steps.push(Step {
                time_stamp_ms: s.time_stamp_ms,
                code_point: expected,
                time_to_type_ms: s.time_to_type_ms,
                typo: s.typo,
            });
        }
        self.garbage.clear();
        self.typo = false;
        true
    }

    fn handle_skipped_character(&mut self) -> bool {
        let pos = self.pos();
        if pos + RECOVER_BUFFER_LENGTH + 1 > self.len()
            || self.garbage.len() < RECOVER_BUFFER_LENGTH
        {
            return false;
        }
        for i in 0..RECOVER_BUFFER_LENGTH {
            if self.chars[pos + i + 1] != self.garbage[i].code_point {
                return false;
            }
        }
        let first_ts = self.garbage[0].time_stamp_ms;
        self.steps.push(Step {
            time_stamp_ms: first_ts,
            code_point: self.chars[pos],
            time_to_type_ms: 0,
            typo: true,
        });
        let rest: Vec<Step> = self.garbage.clone();
        for s in rest {
            let expected = self.chars[self.pos()];
            self.steps.push(Step {
                time_stamp_ms: s.time_stamp_ms,
                code_point: expected,
                time_to_type_ms: s.time_to_type_ms,
                typo: s.typo,
            });
        }
        self.garbage.clear();
        self.typo = false;
        true
    }
}

fn char_str(cp: u32) -> String {
    char::from_u32(cp)
        .map(|c| c.to_string())
        .unwrap_or_else(|| "?".to_string())
}

fn normalize_cp(cp: u32) -> u32 {
    match cp {
        0x2018 | 0x2019 => 0x0027, // curly single quotes -> '
        0x201C | 0x201D => 0x0022, // curly double quotes -> "
        0x2013 | 0x2014 => 0x002d, // en/em dash -> -
        0x00A0 => 0x0020,          // nbsp -> space
        _ => cp,
    }
}

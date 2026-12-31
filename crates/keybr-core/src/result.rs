use std::collections::{BTreeMap, HashMap};
use serde::{Deserialize, Serialize};

use crate::keyboard::LayoutId;
use crate::phonetic::Letter;
use crate::text_input::Sample;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum TextType {
    #[default]
    Generated,
    Natural,
    Numbers,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum SpeedUnit {
    #[default]
    Wpm,
    Cpm,
    Wps,
    Cps,
}

impl SpeedUnit {
    pub fn factor(self) -> f64 {
        match self {
            SpeedUnit::Wpm => 1.0 / 5.0,
            SpeedUnit::Cpm => 1.0,
            SpeedUnit::Wps => 1.0 / 300.0,
            SpeedUnit::Cps => 1.0 / 60.0,
        }
    }

    pub fn measure(self, cpm: f64) -> f64 {
        cpm * self.factor()
    }
}

pub fn time_to_speed(ms: f64) -> f64 {
    if !ms.is_finite() || ms <= 0.0 {
        0.0
    } else {
        60_000.0 / ms
    }
}

pub fn speed_to_time(cpm: f64) -> f64 {
    if !cpm.is_finite() || cpm <= 0.0 {
        0.0
    } else {
        1000.0 / (cpm / 60.0)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ResultRecord {
    pub layout: LayoutId,
    pub text_type: TextType,
    pub time_stamp_ms: u64,
    pub length: usize,
    pub time_ms: u64,
    pub errors: usize,
    pub histogram: Vec<Sample>,
}

impl ResultRecord {
    pub fn complexity(&self) -> usize {
        self.histogram.len()
    }

    pub fn speed_cpm(&self) -> f64 {
        if self.length > 0 && self.time_ms > 0 && !self.histogram.is_empty() {
            (self.length as f64 / (self.time_ms as f64 / 1000.0)) * 60.0
        } else {
            0.0
        }
    }

    pub fn accuracy(&self) -> f64 {
        if self.length > 0 {
            (self.length.saturating_sub(self.errors)) as f64 / self.length as f64
        } else {
            0.0
        }
    }

    pub fn score(&self) -> f64 {
        let complexity = self.complexity();
        if self.length > 0 && self.time_ms > 0 && complexity > 0 {
            ((self.speed_cpm() * complexity as f64) / (self.errors as f64 + 1.0))
                * (self.length as f64 / 50.0)
        } else {
            0.0
        }
    }

    pub fn validate(&self) -> bool {
        self.length >= 10
            && self.time_ms >= 1000
            && self.complexity() >= 3
            && self.speed_cpm() >= 1.0
            && self.histogram.iter().all(|s| s.validate())
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct KeySample {
    pub index: usize,
    pub time_stamp_ms: u64,
    pub hit_count: usize,
    pub miss_count: usize,
    pub time_to_type: u64,
    pub filtered_time_to_type: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct KeyStats {
    pub letter: Letter,
    pub samples: Vec<KeySample>,
    pub time_to_type: Option<f64>,
    pub best_time_to_type: Option<f64>,
}

#[derive(Debug, Clone)]
pub struct KeyStatsMap {
    pub letters: Vec<Letter>,
    stats: HashMap<u32, KeyStats>,
}

impl KeyStatsMap {
    pub fn build(letters: &[Letter], results: &[ResultRecord]) -> Self {
        let mut map: HashMap<u32, (Vec<KeySample>, Option<f64>, Option<f64>, usize)> = letters
            .iter()
            .map(|l| (l.code_point, (Vec::new(), None, None, 0)))
            .collect();

        const ALPHA: f64 = 0.1;

        for (result_idx, result) in results.iter().enumerate() {
            for sample in &result.histogram {
                if let Some(entry) = map.get_mut(&sample.code_point) {
                    if sample.time_to_type > 0 {
                        let raw = sample.time_to_type as f64;
                        let filtered = match entry.1 {
                            Some(prev) => ALPHA * raw + (1.0 - ALPHA) * prev,
                            None => raw,
                        };
                        entry.1 = Some(filtered);
                        entry.2 = Some(entry.2.map_or(filtered, |best| best.min(filtered)));
                        entry.0.push(KeySample {
                            index: result_idx,
                            time_stamp_ms: result.time_stamp_ms,
                            hit_count: sample.hit_count,
                            miss_count: sample.miss_count,
                            time_to_type: sample.time_to_type,
                            filtered_time_to_type: filtered,
                        });
                    }
                    entry.3 += 1;
                }
            }
        }

        let stats = letters
            .iter()
            .map(|l| {
                let (samples, time_to_type, best_time_to_type, _) =
                    map.remove(&l.code_point).unwrap_or_default();
                (
                    l.code_point,
                    KeyStats {
                        letter: l.clone(),
                        samples,
                        time_to_type,
                        best_time_to_type,
                    },
                )
            })
            .collect();

        Self {
            letters: letters.to_vec(),
            stats,
        }
    }

    pub fn get(&self, cp: u32) -> Option<&KeyStats> {
        self.stats.get(&cp)
    }

    pub fn iter(&self) -> impl Iterator<Item = &KeyStats> {
        self.letters.iter().filter_map(|l| self.stats.get(&l.code_point))
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Metric {
    pub last: f64,
    pub delta: f64,
    pub min: f64,
    pub max: f64,
    pub avg: f64,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct SummaryStats {
    pub count: usize,
    pub time_ms: u64,
    pub speed: Metric,
    pub accuracy: Metric,
    pub score: Metric,
}

impl SummaryStats {
    pub fn from_results(results: &[ResultRecord]) -> Self {
        let mut s = Self::default();
        let mut speed_sum = 0.0;
        let mut acc_sum = 0.0;
        let mut score_sum = 0.0;

        for r in results {
            s.count += 1;
            s.time_ms += r.time_ms;
            let spd = r.speed_cpm();
            let acc = r.accuracy();
            let scr = r.score();

            update_metric(&mut s.speed, &mut speed_sum, s.count, spd);
            update_metric(&mut s.accuracy, &mut acc_sum, s.count, acc);
            update_metric(&mut s.score, &mut score_sum, s.count, scr);
        }
        s
    }
}

fn update_metric(m: &mut Metric, sum: &mut f64, count: usize, value: f64) {
    if count == 1 {
        m.last = value;
        m.delta = value;
        *sum = value;
        m.min = value;
        m.max = value;
        m.avg = value;
    } else {
        m.last = value;
        m.delta = value - m.avg;
        *sum += value;
        m.min = m.min.min(value);
        m.max = m.max.max(value);
        m.avg = *sum / count as f64;
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DailyStats {
    pub date_key: String, // YYYY-MM-DD (UTC day bucket from timestamp)
    pub count: usize,
    pub time_ms: u64,
    pub avg_speed_cpm: f64,
    pub avg_accuracy: f64,
}

pub fn daily_stats(results: &[ResultRecord]) -> Vec<DailyStats> {
    let mut groups: BTreeMap<String, Vec<&ResultRecord>> = BTreeMap::new();
    for r in results {
        let key = day_key_from_ms(r.time_stamp_ms);
        groups.entry(key).or_default().push(r);
    }
    groups
        .into_iter()
        .map(|(date_key, list)| {
            let count = list.len();
            let time_ms: u64 = list.iter().map(|r| r.time_ms).sum();
            let avg_speed_cpm = list.iter().map(|r| r.speed_cpm()).sum::<f64>() / count as f64;
            let avg_accuracy = list.iter().map(|r| r.accuracy()).sum::<f64>() / count as f64;
            DailyStats {
                date_key,
                count,
                time_ms,
                avg_speed_cpm,
                avg_accuracy,
            }
        })
        .collect()
}

pub fn day_key_from_ms(ms: u64) -> String {
    // Civil date from Unix epoch days (Howard Hinnant algorithm).
    let days = (ms / 86_400_000) as i64;
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146_096) / 365;
    let y = yoe as i64 + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = y + if m <= 2 { 1 } else { 0 };
    format!("{:04}-{:02}-{:02}", year, m, d)
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Streak {
    pub level: f64,
    pub length: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AccuracyStreaks {
    pub current: Vec<Streak>,
    pub longest: Vec<Streak>,
}

impl AccuracyStreaks {
    pub fn compute(results: &[ResultRecord]) -> Self {
        let levels = [1.0, 0.97, 0.95];
        let mut current = vec![0usize; 3];
        let mut longest = vec![0usize; 3];

        for r in results {
            let acc = r.accuracy();
            for (idx, &lvl) in levels.iter().enumerate() {
                if acc + 1e-9 >= lvl {
                    current[idx] += 1;
                    if current[idx] > longest[idx] {
                        longest[idx] = current[idx];
                    }
                } else {
                    current[idx] = 0;
                }
            }
        }

        Self {
            current: levels
                .iter()
                .zip(current)
                .map(|(&level, length)| Streak { level, length })
                .collect(),
            longest: levels
                .iter()
                .zip(longest)
                .map(|(&level, length)| Streak { level, length })
                .collect(),
        }
    }
}

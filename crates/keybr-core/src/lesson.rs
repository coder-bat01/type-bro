use std::cmp::Ordering;
use std::collections::HashSet;
use serde::{Deserialize, Serialize};

use crate::keyboard::{Keyboard, LayoutId};
use crate::phonetic::{Filter, Letter, PhoneticModel};
use crate::rand::LcgRng;
use crate::result::{speed_to_time, time_to_speed, KeySample, KeyStats, KeyStatsMap};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GuidedSettings {
    pub layout: LayoutId,
    pub target_speed_cpm: f64,
    pub length_factor: f64,
    pub natural_words: bool,
    pub keyboard_order: bool,
    pub alphabet_size: f64,
    pub recover_keys: bool,
    pub capitals: f64,
    pub punctuators: f64,
    pub repeat_words: usize,
}

impl Default for GuidedSettings {
    fn default() -> Self {
        Self {
            layout: LayoutId::EnUs,
            target_speed_cpm: 175.0, // 35 WPM
            length_factor: 0.0,
            natural_words: true,
            keyboard_order: false,
            alphabet_size: 0.0,
            recover_keys: false,
            capitals: 0.0,
            punctuators: 0.0,
            repeat_words: 1,
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct Target {
    pub target_speed_cpm: f64,
}

impl Target {
    pub fn new(target_speed_cpm: f64) -> Self {
        Self {
            target_speed_cpm: target_speed_cpm.clamp(75.0, 750.0),
        }
    }

    pub fn confidence(&self, time_to_type_ms: Option<f64>) -> Option<f64> {
        let t = time_to_type_ms?;
        if !t.is_finite() || t <= 0.0 {
            return None;
        }
        Some(speed_to_time(self.target_speed_cpm) / t)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LessonKey {
    pub letter: Letter,
    pub samples_count: usize,
    pub time_to_type: Option<f64>,
    pub best_time_to_type: Option<f64>,
    pub confidence: Option<f64>,
    pub best_confidence: Option<f64>,
    pub is_included: bool,
    pub is_focused: bool,
    pub is_forced: bool,
}

impl LessonKey {
    pub fn from_stats(stats: &KeyStats, target: Target) -> Self {
        Self {
            letter: stats.letter.clone(),
            samples_count: stats.samples.len(),
            time_to_type: stats.time_to_type,
            best_time_to_type: stats.best_time_to_type,
            confidence: target.confidence(stats.time_to_type),
            best_confidence: target.confidence(stats.best_time_to_type),
            is_included: false,
            is_focused: false,
            is_forced: false,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LessonKeys {
    pub keys: Vec<LessonKey>,
}

impl LessonKeys {
    pub fn included(&self) -> Vec<&LessonKey> {
        self.keys.iter().filter(|k| k.is_included).collect()
    }

    pub fn focused(&self) -> Option<&LessonKey> {
        self.keys.iter().find(|k| k.is_focused)
    }
}

pub struct GuidedLesson<'a> {
    pub settings: GuidedSettings,
    pub keyboard: Keyboard,
    pub model: &'a PhoneticModel,
    pub dictionary: Vec<String>,
}

impl<'a> GuidedLesson<'a> {
    pub fn new(
        settings: GuidedSettings,
        model: &'a PhoneticModel,
        word_list: &[String],
    ) -> Self {
        let keyboard = Keyboard::new(settings.layout);
        let code_points = keyboard.code_points();
        let dictionary = word_list
            .iter()
            .filter(|w| w.chars().count() > 2 && w.chars().all(|c| code_points.contains(&(c as u32))))
            .cloned()
            .collect();
        Self {
            settings,
            keyboard,
            model,
            dictionary,
        }
    }

    pub fn ordered_letters(&self) -> Vec<Letter> {
        let mut letters = self.model.restrict_letters(self.keyboard.code_points());
        if self.settings.keyboard_order {
            letters.sort_by(|a, b| {
                self.keyboard
                    .weight(a.code_point)
                    .cmp(&self.keyboard.weight(b.code_point))
                    .then_with(|| b.frequency.partial_cmp(&a.frequency).unwrap_or(Ordering::Equal))
                    .then_with(|| a.code_point.cmp(&b.code_point))
            });
        } else {
            letters.sort_by(|a, b| {
                b.frequency
                    .partial_cmp(&a.frequency)
                    .unwrap_or(Ordering::Equal)
                    .then_with(|| a.code_point.cmp(&b.code_point))
            });
        }
        letters
    }

    pub fn update(&self, key_stats_map: &KeyStatsMap) -> LessonKeys {
        let letters = self.ordered_letters();
        let min_size = 6usize.min(letters.len());
        let max_size = min_size
            + ((letters.len().saturating_sub(min_size)) as f64
                * self.settings.alphabet_size.clamp(0.0, 1.0))
                .round() as usize;

        let target = Target::new(self.settings.target_speed_cpm);
        let mut keys: Vec<LessonKey> = letters
            .iter()
            .filter_map(|l| key_stats_map.get(l.code_point))
            .map(|st| LessonKey::from_stats(st, target))
            .collect();

        for i in 0..keys.len() {
            let included_count = keys.iter().filter(|k| k.is_included).count();
            if included_count < min_size {
                keys[i].is_included = true;
                continue;
            }
            if included_count < max_size {
                keys[i].is_included = true;
                keys[i].is_forced = true;
                continue;
            }
            if keys[i].best_confidence.unwrap_or(0.0) >= 1.0 {
                keys[i].is_included = true;
                continue;
            }
            let all_mastered = keys.iter().filter(|k| k.is_included).all(|k| {
                if self.settings.recover_keys {
                    k.confidence.unwrap_or(0.0) >= 1.0
                } else {
                    k.best_confidence.unwrap_or(0.0) >= 1.0
                }
            });
            if all_mastered {
                keys[i].is_included = true;
            }
        }

        let confidence_of = |k: &LessonKey| -> f64 {
            if self.settings.recover_keys {
                k.confidence.unwrap_or(0.0)
            } else {
                k.best_confidence.unwrap_or(0.0)
            }
        };

        let mut weakest_idx: Option<(usize, f64)> = None;
        for (idx, k) in keys.iter().enumerate() {
            if k.is_included {
                let c = confidence_of(k);
                if c < 1.0 {
                    match weakest_idx {
                        None => weakest_idx = Some((idx, c)),
                        Some((_, best_c)) if c < best_c => weakest_idx = Some((idx, c)),
                        _ => {}
                    }
                }
            }
        }
        if let Some((idx, _)) = weakest_idx {
            keys[idx].is_included = true;
            keys[idx].is_focused = true;
        }

        LessonKeys { keys }
    }

    pub fn generate(&self, lesson_keys: &LessonKeys, rng: &mut LcgRng) -> String {
        let allowed: HashSet<u32> = lesson_keys
            .included()
            .into_iter()
            .map(|k| k.letter.code_point)
            .collect();
        let focused = lesson_keys.focused().map(|k| k.letter.code_point);
        let filter = Filter::new(allowed, focused);

        let natural_candidates: Vec<&String> = if self.settings.natural_words {
            let mut matched: Vec<&String> = self
                .dictionary
                .iter()
                .filter(|w| {
                    let has_focus = match filter.focused {
                        Some(f) => w.chars().any(|c| (c as u32) == f),
                        None => true,
                    };
                    has_focus && w.chars().all(|c| filter.includes(c as u32))
                })
                .take(1000)
                .collect();
            matched.shrink_to_fit();
            matched
        } else {
            Vec::new()
        };

        let mut natural_pool: Vec<String> = natural_candidates.into_iter().cloned().collect();
        if self.settings.natural_words {
            while natural_pool.len() < 15 {
                let w = self.model.next_word(&filter, rng);
                if w.is_empty() {
                    break;
                }
                natural_pool.push(w);
            }
        }

        let punctuators: Vec<Letter> = Letter::punctuators()
            .into_iter()
            .filter(|l| self.keyboard.code_points().contains(&l.code_point))
            .collect();

        let target_len = 100 + (self.settings.length_factor.clamp(0.0, 1.0) * 100.0).round() as usize;
        let repeat = self.settings.repeat_words.clamp(1, 10);
        let mut words: Vec<String> = Vec::new();
        let mut chars_len = 0usize;
        let mut last_raw = String::new();

        loop {
            let mut base = String::new();
            for _ in 0..3 {
                let cand = if self.settings.natural_words && !natural_pool.is_empty() {
                    rng.sample(&natural_pool).cloned().unwrap_or_default()
                } else {
                    self.model.next_word(&filter, rng)
                };
                base = cand;
                if base != last_raw {
                    break;
                }
            }
            if base.is_empty() {
                base = "?".to_string();
            }
            last_raw = base.clone();

            let word = mangle_word(
                base,
                &self.settings,
                &punctuators,
                &natural_pool,
                &filter,
                self.model,
                rng,
            );

            for _ in 0..repeat {
                chars_len += word.chars().count();
                words.push(word.clone());
                if chars_len >= target_len {
                    return words.join(" ");
                }
            }
        }
    }
}

fn mangle_word(
    mut word: String,
    settings: &GuidedSettings,
    punctuators: &[Letter],
    natural_pool: &[String],
    filter: &Filter,
    model: &PhoneticModel,
    rng: &mut LcgRng,
) -> String {
    if settings.capitals > 0.0 && settings.capitals >= rng.next_f64() {
        let mut chars = word.chars();
        if let Some(first) = chars.next() {
            let upper: String = first.to_uppercase().collect();
            word = format!("{}{}", upper, chars.as_str());
        }
    }
    if settings.punctuators > 0.0
        && !punctuators.is_empty()
        && settings.punctuators >= rng.next_f64()
    {
        if let Some(p) = rng.weighted_sample(punctuators, |l| l.frequency) {
            match p.code_point {
                33 => word.push('!'),
                34 => word = format!("\"{}\"", word),
                39 => word = format!("'{}'", word),
                44 => word.push(','),
                45 => {
                    let next = if settings.natural_words && !natural_pool.is_empty() {
                        rng.sample(natural_pool).cloned().unwrap_or_default()
                    } else {
                        model.next_word(filter, rng)
                    };
                    if !next.is_empty() {
                        word = format!("{}-{}", word, next);
                    }
                }
                46 => word.push('.'),
                58 => word.push(':'),
                59 => word.push(';'),
                63 => word.push('?'),
                _ => {}
            }
        }
    }
    word
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LearningRate {
    pub certainty: Option<f64>,
    pub learning_rate: Option<f64>,
    pub remaining_lessons: Option<usize>,
}

impl LearningRate {
    pub fn compute(samples: &[KeySample], target_speed_cpm: f64) -> Option<Self> {
        let start = samples.len().saturating_sub(30);
        let recent = &samples[start..];
        if recent.is_empty() {
            return None;
        }
        let session = find_latest_session(recent);
        let active = if session.is_empty() { recent } else { session };
        if active.len() < 2 {
            return Some(Self {
                certainty: None,
                learning_rate: None,
                remaining_lessons: None,
            });
        }

        let xs: Vec<f64> = active.iter().map(|s| (s.index + 1) as f64).collect();
        let ys: Vec<f64> = active
            .iter()
            .map(|s| time_to_speed(s.filtered_time_to_type))
            .collect();
        let degree = if active.len() > 20 {
            3
        } else if active.len() > 10 {
            2
        } else {
            1
        };

        let coeffs = poly_regression(&xs, &ys, degree)?;
        let r2 = r_squared(&xs, &ys, &coeffs);
        if r2 >= 0.5 {
            let last_x = *xs.last().unwrap();
            let deriv = poly_derivative_eval(&coeffs, last_x);
            let mut remaining = None;
            for i in 1..=50 {
                if poly_eval(&coeffs, last_x + i as f64) >= target_speed_cpm {
                    remaining = Some(i);
                    break;
                }
            }
            Some(Self {
                certainty: Some(r2),
                learning_rate: Some(deriv),
                remaining_lessons: remaining,
            })
        } else {
            Some(Self {
                certainty: None,
                learning_rate: None,
                remaining_lessons: None,
            })
        }
    }
}

fn find_latest_session(samples: &[KeySample]) -> &[KeySample] {
    // Break session if gap > 10 minutes between consecutive samples.
    const MAX_GAP_MS: u64 = 10 * 60 * 1000;
    let mut start = 0usize;
    for i in 1..samples.len() {
        if samples[i].time_stamp_ms.saturating_sub(samples[i - 1].time_stamp_ms) > MAX_GAP_MS {
            start = i;
        }
    }
    &samples[start..]
}

fn poly_regression(xs: &[f64], ys: &[f64], degree: usize) -> Option<Vec<f64>> {
    let n = xs.len();
    if n != ys.len() || n == 0 {
        return None;
    }
    let size = degree + 1;
    let mut mat = vec![vec![0.0f64; size + 1]; size];
    for i in 0..size {
        for j in 0..size {
            let mut t = 0.0;
            for &x in xs {
                t += x.powi((i + j) as i32);
            }
            mat[i][j] = t;
        }
        let mut rhs = 0.0;
        for (&x, &y) in xs.iter().zip(ys.iter()) {
            rhs += x.powi(i as i32) * y;
        }
        mat[i][size] = rhs;
    }

    // Gaussian elimination with partial pivoting.
    for i in 0..size {
        let mut max_row = i;
        for j in (i + 1)..size {
            if mat[j][i].abs() > mat[max_row][i].abs() {
                max_row = j;
            }
        }
        mat.swap(i, max_row);
        if mat[i][i].abs() < 1e-12 {
            return None;
        }
        for j in (i + 1)..size {
            let factor = mat[j][i] / mat[i][i];
            for k in i..=size {
                mat[j][k] -= factor * mat[i][k];
            }
        }
    }

    let mut coeffs = vec![0.0f64; size];
    for i in (0..size).rev() {
        let mut s = 0.0;
        for j in (i + 1)..size {
            s += mat[i][j] * coeffs[j];
        }
        coeffs[i] = (mat[i][size] - s) / mat[i][i];
    }
    Some(coeffs)
}

fn poly_eval(coeffs: &[f64], x: f64) -> f64 {
    coeffs
        .iter()
        .enumerate()
        .map(|(i, &c)| c * x.powi(i as i32))
        .sum()
}

fn poly_derivative_eval(coeffs: &[f64], x: f64) -> f64 {
    coeffs
        .iter()
        .enumerate()
        .skip(1)
        .map(|(i, &c)| (i as f64) * c * x.powi((i - 1) as i32))
        .sum()
}

fn r_squared(xs: &[f64], ys: &[f64], coeffs: &[f64]) -> f64 {
    let mean = ys.iter().sum::<f64>() / ys.len() as f64;
    let ss_tot: f64 = ys.iter().map(|&y| (y - mean).powi(2)).sum();
    if ss_tot <= 1e-12 {
        return 0.0;
    }
    let ss_res: f64 = xs
        .iter()
        .zip(ys.iter())
        .map(|(&x, &y)| (y - poly_eval(coeffs, x)).powi(2))
        .sum();
    1.0 - (ss_res / ss_tot)
}

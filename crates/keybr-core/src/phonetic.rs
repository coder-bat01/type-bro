use std::collections::{HashMap, HashSet};
use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::rand::LcgRng;

const SIGNATURE: &[u8; 9] = b"keybr.com";
const MIN_WORD_LEN: usize = 3;
const MAX_WORD_LEN: usize = 10;
const SPACE_CP: u32 = 0x0020;

#[derive(Debug, Error)]
pub enum PhoneticError {
    #[error("unexpected end of phonetic model data")]
    UnexpectedEof,
    #[error("invalid phonetic model signature")]
    InvalidSignature,
    #[error("corrupt phonetic model segment data")]
    CorruptData,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Letter {
    pub code_point: u32,
    pub frequency: f64,
    pub label: String,
}

impl Letter {
    pub fn new(code_point: u32, frequency: f64) -> Self {
        let ch = char::from_u32(code_point).unwrap_or('?');
        Self {
            code_point,
            frequency,
            label: ch.to_string(),
        }
    }

    pub fn punctuators() -> Vec<Letter> {
        vec![
            Letter::new(0x002c, 9.0), // ,
            Letter::new(0x002e, 8.0), // .
            Letter::new(0x0021, 2.0), // !
            Letter::new(0x003f, 2.0), // ?
            Letter::new(0x003b, 1.0), // ;
            Letter::new(0x003a, 1.0), // :
            Letter::new(0x0027, 1.0), // '
            Letter::new(0x0022, 1.0), // "
            Letter::new(0x002d, 1.0), // -
        ]
    }
}

#[derive(Debug, Clone)]
pub struct Filter {
    pub allowed: Option<HashSet<u32>>,
    pub focused: Option<u32>,
}

impl Filter {
    pub fn empty() -> Self {
        Self {
            allowed: None,
            focused: None,
        }
    }

    pub fn new(allowed: impl IntoIterator<Item = u32>, focused: Option<u32>) -> Self {
        let set: HashSet<u32> = allowed.into_iter().collect();
        Self {
            allowed: Some(set),
            focused,
        }
    }

    pub fn includes(&self, cp: u32) -> bool {
        match &self.allowed {
            Some(set) => set.contains(&cp),
            None => true,
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct Entry {
    pub code_point: u32,
    pub frequency: u8,
}

#[derive(Debug, Clone)]
struct Chain {
    order: usize,
    alphabet: Vec<u32>,
    size: usize,
    segments: usize,
    offsets: Vec<usize>,
    cp_to_index: HashMap<u32, usize>,
}

impl Chain {
    fn new(order: usize, alphabet: Vec<u32>) -> Result<Self, PhoneticError> {
        if order < 1 {
            return Err(PhoneticError::CorruptData);
        }
        let size = alphabet.len();
        let segments = size
            .checked_pow((order - 1) as u32)
            .ok_or(PhoneticError::CorruptData)?;
        let mut offsets = vec![0usize; order];
        for (i, slot) in offsets.iter_mut().enumerate() {
            *slot = size
                .checked_pow((order - i - 1) as u32)
                .ok_or(PhoneticError::CorruptData)?;
        }
        let mut cp_to_index = HashMap::with_capacity(size);
        for (idx, &cp) in alphabet.iter().enumerate() {
            cp_to_index.insert(cp, idx);
        }
        Ok(Self {
            order,
            alphabet,
            size,
            segments,
            offsets,
            cp_to_index,
        })
    }

    fn segment_index(&self, chain: &[u32]) -> usize {
        let len = chain.len();
        let mut index = 0usize;
        for i in 0..(self.order - 1) {
            let signed_pos = len as isize - self.order as isize + i as isize + 1;
            let cp = if signed_pos >= 0 && (signed_pos as usize) < len {
                chain[signed_pos as usize]
            } else {
                SPACE_CP
            };
            let idx = self.cp_to_index.get(&cp).copied().unwrap_or(0);
            index += idx * self.offsets[i + 1];
        }
        index
    }
}

#[derive(Debug, Clone)]
pub struct TransitionTable {
    chain: Chain,
    segments: Vec<Vec<Entry>>,
}

impl TransitionTable {
    /// Parses a binary `model-*.data` buffer from `keybr.com`.
    pub fn load(bytes: &[u8]) -> Result<Self, PhoneticError> {
        let mut pos = 0usize;
        let take_bytes = |n: usize, pos: &mut usize| -> Result<&[u8], PhoneticError> {
            if *pos + n > bytes.len() {
                return Err(PhoneticError::UnexpectedEof);
            }
            let slice = &bytes[*pos..*pos + n];
            *pos += n;
            Ok(slice)
        };
        let take_u8 = |pos: &mut usize| -> Result<u8, PhoneticError> {
            Ok(take_bytes(1, pos)?[0])
        };
        let take_u16_be = |pos: &mut usize| -> Result<u16, PhoneticError> {
            let b = take_bytes(2, pos)?;
            Ok(u16::from_be_bytes([b[0], b[1]]))
        };

        let sig = take_bytes(SIGNATURE.len(), &mut pos)?;
        if sig != SIGNATURE {
            return Err(PhoneticError::InvalidSignature);
        }

        let order = take_u8(&mut pos)? as usize;
        let size = take_u8(&mut pos)? as usize;
        let mut alphabet = Vec::with_capacity(size);
        for _ in 0..size {
            alphabet.push(take_u16_be(&mut pos)? as u32);
        }

        let chain = Chain::new(order, alphabet)?;
        let mut segments = Vec::with_capacity(chain.segments);
        for _ in 0..chain.segments {
            let seg_len = take_u8(&mut pos)? as usize;
            if seg_len > chain.size {
                return Err(PhoneticError::CorruptData);
            }
            let mut seg = Vec::with_capacity(seg_len);
            for _ in 0..seg_len {
                let idx = take_u8(&mut pos)? as usize;
                if idx >= chain.size {
                    return Err(PhoneticError::CorruptData);
                }
                let frequency = take_u8(&mut pos)?;
                if frequency == 0 {
                    return Err(PhoneticError::CorruptData);
                }
                seg.push(Entry {
                    code_point: chain.alphabet[idx],
                    frequency,
                });
            }
            segments.push(seg);
        }

        if pos != bytes.len() {
            return Err(PhoneticError::CorruptData);
        }

        Ok(Self { chain, segments })
    }

    pub fn segment(&self, chain: &[u32]) -> &[Entry] {
        let idx = self.chain.segment_index(chain);
        &self.segments[idx]
    }

    pub fn alphabet(&self) -> &[u32] {
        &self.chain.alphabet
    }

    pub fn letters(&self) -> Vec<Letter> {
        let mut totals: HashMap<u32, f64> = self
            .chain
            .alphabet
            .iter()
            .filter(|&&cp| cp != SPACE_CP)
            .map(|&cp| (cp, 0.0))
            .collect();
        for seg in &self.segments {
            for entry in seg {
                if let Some(total) = totals.get_mut(&entry.code_point) {
                    *total += entry.frequency as f64;
                }
            }
        }
        let sum: f64 = totals.values().sum();
        let mut out: Vec<Letter> = totals
            .into_iter()
            .map(|(cp, f)| {
                let mut l = Letter::new(cp, if sum > 0.0 { f / sum } else { 0.0 });
                l.label = char::from_u32(cp)
                    .map(|c| c.to_string())
                    .unwrap_or_else(|| "?".to_string());
                l
            })
            .collect();
        out.sort_by(|a, b| a.code_point.cmp(&b.code_point));
        out
    }
}

#[derive(Debug, Clone)]
struct PrefixList {
    map: HashMap<u32, Vec<Vec<u32>>>,
}

impl PrefixList {
    fn build(table: &TransitionTable) -> Self {
        let mut map: HashMap<u32, Vec<Vec<u32>>> = table
            .alphabet()
            .iter()
            .map(|&cp| (cp, Vec::new()))
            .collect();

        fn walk(
            table: &TransitionTable,
            word: &mut Vec<u32>,
            map: &mut HashMap<u32, Vec<Vec<u32>>>,
        ) {
            for entry in table.segment(word) {
                if entry.code_point != SPACE_CP {
                    word.push(entry.code_point);
                    let prefix = word.clone();
                    if let Some(list) = map.get_mut(&entry.code_point) {
                        list.push(prefix);
                    }
                    if word.len() < MIN_WORD_LEN {
                        walk(table, word, map);
                    }
                    word.pop();
                }
            }
        }

        let mut word = Vec::with_capacity(MIN_WORD_LEN);
        walk(table, &mut word, &mut map);
        Self { map }
    }

    fn find_prefixes(&self, filter: &Filter) -> Vec<Vec<u32>> {
        let Some(focused) = filter.focused else {
            return Vec::new();
        };
        let matching: Vec<Vec<u32>> = self
            .map
            .get(&focused)
            .map(|list| {
                list.iter()
                    .filter(|p| p.iter().all(|&cp| filter.includes(cp)))
                    .cloned()
                    .collect()
            })
            .unwrap_or_default();
        if matching.is_empty() {
            vec![vec![focused]]
        } else {
            matching
        }
    }
}

#[derive(Debug, Clone)]
pub struct PhoneticModel {
    table: TransitionTable,
    letters: Vec<Letter>,
    prefixes: PrefixList,
}

impl PhoneticModel {
    pub fn from_bytes(bytes: &[u8]) -> Result<Self, PhoneticError> {
        let table = TransitionTable::load(bytes)?;
        let letters = table.letters();
        let prefixes = PrefixList::build(&table);
        Ok(Self {
            table,
            letters,
            prefixes,
        })
    }

    pub fn letters(&self) -> &[Letter] {
        &self.letters
    }

    pub fn restrict_letters(&self, allowed: &HashSet<u32>) -> Vec<Letter> {
        self.letters
            .iter()
            .filter(|l| allowed.contains(&l.code_point))
            .cloned()
            .collect()
    }

    pub fn next_word(&self, filter: &Filter, rng: &mut LcgRng) -> String {
        let prefixes = self.prefixes.find_prefixes(filter);
        let mut word: Vec<u32> = Vec::with_capacity(MAX_WORD_LEN + 2);
        let mut attempt = 0u8;

        let seed_prefix = |word: &mut Vec<u32>, attempt: &mut u8, rng: &mut LcgRng| -> bool {
            if *attempt < 5 {
                *attempt += 1;
                word.clear();
                if let Some(p) = rng.sample(&prefixes) {
                    word.extend_from_slice(p);
                }
                true
            } else {
                false
            }
        };

        seed_prefix(&mut word, &mut attempt, rng);

        loop {
            let candidates: Vec<(u32, f64)> = self
                .table
                .segment(&word)
                .iter()
                .filter(|e| {
                    if e.code_point == SPACE_CP {
                        word.len() >= MIN_WORD_LEN
                    } else {
                        filter.includes(e.code_point)
                    }
                })
                .map(|e| {
                    let freq = if e.code_point == SPACE_CP {
                        (e.frequency as f64) * 1.3f64.powi(word.len() as i32)
                    } else {
                        e.frequency as f64
                    };
                    (e.code_point, freq)
                })
                .collect();

            if candidates.is_empty() {
                if seed_prefix(&mut word, &mut attempt, rng) {
                    continue;
                }
                break;
            }

            let Some(&(next_cp, _)) = rng.weighted_sample(&candidates, |&(_, w)| w) else {
                break;
            };

            if next_cp == SPACE_CP {
                break;
            }

            if word.len() > MAX_WORD_LEN {
                if seed_prefix(&mut word, &mut attempt, rng) {
                    continue;
                }
                break;
            }

            word.push(next_cp);
        }

        word.into_iter()
            .filter_map(char::from_u32)
            .collect()
    }
}

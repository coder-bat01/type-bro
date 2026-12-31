use std::collections::{HashMap, HashSet};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
#[serde(rename_all = "kebab-case")]
pub enum LayoutId {
    #[default]
    EnUs,
    EnUk,
    EnColemak,
    EnDvorak,
}

impl LayoutId {
    pub fn id_str(self) -> &'static str {
        match self {
            LayoutId::EnUs => "en-us",
            LayoutId::EnUk => "en-uk",
            LayoutId::EnColemak => "en-colemak",
            LayoutId::EnDvorak => "en-dvorak",
        }
    }

    pub fn display_name(self) -> &'static str {
        match self {
            LayoutId::EnUs => "English (US QWERTY)",
            LayoutId::EnUk => "English (UK QWERTY)",
            LayoutId::EnColemak => "English (Colemak)",
            LayoutId::EnDvorak => "English (Dvorak)",
        }
    }

    pub fn family(self) -> &'static str {
        "en"
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum FingerZone {
    Pinky,
    Ring,
    Middle,
    LeftIndex,
    RightIndex,
    Thumb,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Hand {
    Left,
    Right,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum RowZone {
    Digit,
    Top,
    Home,
    Bottom,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct KeyDef {
    pub id: &'static str,
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
    pub finger: FingerZone,
    pub hand: Hand,
    pub row: RowZone,
    pub homing: bool,
    pub label: Option<&'static str>,
    pub primary: Option<u32>,
    pub shifted: Option<u32>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct KeyCombo {
    pub code_point: u32,
    pub key_id: &'static str,
    pub shift: bool,
    pub complexity: u8,
}

#[derive(Debug, Clone)]
pub struct Keyboard {
    pub layout: LayoutId,
    pub keys: Vec<KeyDef>,
    combos: HashMap<u32, KeyCombo>,
    weights: HashMap<u32, u32>,
    code_points: HashSet<u32>,
}

impl Keyboard {
    pub fn new(layout: LayoutId) -> Self {
        let mut keys = ansi_101_geometry();
        apply_layout(&mut keys, layout);

        let mut combos: HashMap<u32, KeyCombo> = HashMap::new();
        let mut weights: HashMap<u32, u32> = HashMap::new();
        let mut code_points: HashSet<u32> = HashSet::new();

        for key in &keys {
            let row_weight = match key.row {
                RowZone::Home => 1,
                RowZone::Top => 2,
                _ => 1000,
            };

            if let Some(cp) = key.primary {
                let combo = KeyCombo {
                    code_point: cp,
                    key_id: key.id,
                    shift: false,
                    complexity: 1,
                };
                insert_combo(&mut combos, combo);
                weights.entry(cp).or_insert(row_weight);
                code_points.insert(cp);
            }
            if let Some(cp) = key.shifted {
                let combo = KeyCombo {
                    code_point: cp,
                    key_id: key.id,
                    shift: true,
                    complexity: 2,
                };
                insert_combo(&mut combos, combo);
                weights.entry(cp).or_insert(row_weight);
                code_points.insert(cp);
            }
        }

        Self {
            layout,
            keys,
            combos,
            weights,
            code_points,
        }
    }

    pub fn code_points(&self) -> &HashSet<u32> {
        &self.code_points
    }

    pub fn weight(&self, cp: u32) -> u32 {
        self.weights.get(&cp).copied().unwrap_or(1000)
    }

    pub fn combo(&self, cp: u32) -> Option<KeyCombo> {
        self.combos.get(&cp).copied()
    }
}

fn insert_combo(combos: &mut HashMap<u32, KeyCombo>, combo: KeyCombo) {
    match combos.get(&combo.code_point) {
        Some(existing) if existing.complexity <= combo.complexity => {}
        _ => {
            combos.insert(combo.code_point, combo);
        }
    }
}

fn key(
    id: &'static str,
    x: f64,
    y: f64,
    w: f64,
    finger: FingerZone,
    hand: Hand,
    row: RowZone,
    homing: bool,
    label: Option<&'static str>,
) -> KeyDef {
    KeyDef {
        id,
        x,
        y,
        w,
        h: 1.0,
        finger,
        hand,
        row,
        homing,
        label,
        primary: None,
        shifted: None,
    }
}

fn ansi_101_geometry() -> Vec<KeyDef> {
    use FingerZone::*;
    use Hand::*;
    use RowZone::*;
    vec![
        key("Backquote", 0.0, 0.0, 1.0, Pinky, Left, Digit, false, None),
        key("Digit1", 1.0, 0.0, 1.0, Pinky, Left, Digit, false, None),
        key("Digit2", 2.0, 0.0, 1.0, Ring, Left, Digit, false, None),
        key("Digit3", 3.0, 0.0, 1.0, Middle, Left, Digit, false, None),
        key("Digit4", 4.0, 0.0, 1.0, LeftIndex, Left, Digit, false, None),
        key("Digit5", 5.0, 0.0, 1.0, LeftIndex, Left, Digit, false, None),
        key("Digit6", 6.0, 0.0, 1.0, RightIndex, Right, Digit, false, None),
        key("Digit7", 7.0, 0.0, 1.0, RightIndex, Right, Digit, false, None),
        key("Digit8", 8.0, 0.0, 1.0, Middle, Right, Digit, false, None),
        key("Digit9", 9.0, 0.0, 1.0, Ring, Right, Digit, false, None),
        key("Digit0", 10.0, 0.0, 1.0, Pinky, Right, Digit, false, None),
        key("Minus", 11.0, 0.0, 1.0, Pinky, Right, Digit, false, None),
        key("Equal", 12.0, 0.0, 1.0, Pinky, Right, Digit, false, None),
        key("Backspace", 13.0, 0.0, 2.0, Pinky, Right, Digit, false, Some("Backspace")),
        key("Tab", 0.0, 1.0, 1.5, Pinky, Left, Top, false, Some("Tab")),
        key("KeyQ", 1.5, 1.0, 1.0, Pinky, Left, Top, false, None),
        key("KeyW", 2.5, 1.0, 1.0, Ring, Left, Top, false, None),
        key("KeyE", 3.5, 1.0, 1.0, Middle, Left, Top, false, None),
        key("KeyR", 4.5, 1.0, 1.0, LeftIndex, Left, Top, false, None),
        key("KeyT", 5.5, 1.0, 1.0, LeftIndex, Left, Top, false, None),
        key("KeyY", 6.5, 1.0, 1.0, RightIndex, Right, Top, false, None),
        key("KeyU", 7.5, 1.0, 1.0, RightIndex, Right, Top, false, None),
        key("KeyI", 8.5, 1.0, 1.0, Middle, Right, Top, false, None),
        key("KeyO", 9.5, 1.0, 1.0, Ring, Right, Top, false, None),
        key("KeyP", 10.5, 1.0, 1.0, Pinky, Right, Top, false, None),
        key("BracketLeft", 11.5, 1.0, 1.0, Pinky, Right, Top, false, None),
        key("BracketRight", 12.5, 1.0, 1.0, Pinky, Right, Top, false, None),
        key("Backslash", 13.5, 1.0, 1.5, Pinky, Right, Top, false, None),
        key("CapsLock", 0.0, 2.0, 1.75, Pinky, Left, Home, false, Some("Caps Lock")),
        key("KeyA", 1.75, 2.0, 1.0, Pinky, Left, Home, false, None),
        key("KeyS", 2.75, 2.0, 1.0, Ring, Left, Home, false, None),
        key("KeyD", 3.75, 2.0, 1.0, Middle, Left, Home, false, None),
        key("KeyF", 4.75, 2.0, 1.0, LeftIndex, Left, Home, true, None),
        key("KeyG", 5.75, 2.0, 1.0, LeftIndex, Left, Home, false, None),
        key("KeyH", 6.75, 2.0, 1.0, RightIndex, Right, Home, false, None),
        key("KeyJ", 7.75, 2.0, 1.0, RightIndex, Right, Home, true, None),
        key("KeyK", 8.75, 2.0, 1.0, Middle, Right, Home, false, None),
        key("KeyL", 9.75, 2.0, 1.0, Ring, Right, Home, false, None),
        key("Semicolon", 10.75, 2.0, 1.0, Pinky, Right, Home, false, None),
        key("Quote", 11.75, 2.0, 1.0, Pinky, Right, Home, false, None),
        key("Enter", 12.75, 2.0, 2.25, Pinky, Right, Home, false, Some("Enter")),
        key("ShiftLeft", 0.0, 3.0, 2.25, Pinky, Left, Bottom, false, Some("Shift")),
        key("KeyZ", 2.25, 3.0, 1.0, Pinky, Left, Bottom, false, None),
        key("KeyX", 3.25, 3.0, 1.0, Ring, Left, Bottom, false, None),
        key("KeyC", 4.25, 3.0, 1.0, Middle, Left, Bottom, false, None),
        key("KeyV", 5.25, 3.0, 1.0, LeftIndex, Left, Bottom, false, None),
        key("KeyB", 6.25, 3.0, 1.0, LeftIndex, Left, Bottom, false, None),
        key("KeyN", 7.25, 3.0, 1.0, RightIndex, Right, Bottom, false, None),
        key("KeyM", 8.25, 3.0, 1.0, RightIndex, Right, Bottom, false, None),
        key("Comma", 9.25, 3.0, 1.0, Middle, Right, Bottom, false, None),
        key("Period", 10.25, 3.0, 1.0, Ring, Right, Bottom, false, None),
        key("Slash", 11.25, 3.0, 1.0, Pinky, Right, Bottom, false, None),
        key("ShiftRight", 12.25, 3.0, 2.75, Pinky, Right, Bottom, false, Some("Shift")),
        key("ControlLeft", 0.0, 4.0, 1.5, Pinky, Left, Bottom, false, Some("Ctrl")),
        key("AltLeft", 1.5, 4.0, 1.5, Pinky, Left, Bottom, false, Some("Alt")),
        key("Space", 3.0, 4.0, 9.0, Thumb, Right, Bottom, false, None),
        key("AltRight", 12.0, 4.0, 1.5, Pinky, Right, Bottom, false, Some("Alt")),
        key("ControlRight", 13.5, 4.0, 1.5, Pinky, Right, Bottom, false, Some("Ctrl")),
    ]
}

fn apply_layout(keys: &mut [KeyDef], layout: LayoutId) {
    let pairs: &[(&str, char, Option<char>)] = match layout {
        LayoutId::EnUs => &[
            ("Backquote", '`', Some('~')),
            ("Digit1", '1', Some('!')),
            ("Digit2", '2', Some('@')),
            ("Digit3", '3', Some('#')),
            ("Digit4", '4', Some('$')),
            ("Digit5", '5', Some('%')),
            ("Digit6", '6', Some('^')),
            ("Digit7", '7', Some('&')),
            ("Digit8", '8', Some('*')),
            ("Digit9", '9', Some('(')),
            ("Digit0", '0', Some(')')),
            ("Minus", '-', Some('_')),
            ("Equal", '=', Some('+')),
            ("KeyQ", 'q', Some('Q')),
            ("KeyW", 'w', Some('W')),
            ("KeyE", 'e', Some('E')),
            ("KeyR", 'r', Some('R')),
            ("KeyT", 't', Some('T')),
            ("KeyY", 'y', Some('Y')),
            ("KeyU", 'u', Some('U')),
            ("KeyI", 'i', Some('I')),
            ("KeyO", 'o', Some('O')),
            ("KeyP", 'p', Some('P')),
            ("BracketLeft", '[', Some('{')),
            ("BracketRight", ']', Some('}')),
            ("Backslash", '\\', Some('|')),
            ("KeyA", 'a', Some('A')),
            ("KeyS", 's', Some('S')),
            ("KeyD", 'd', Some('D')),
            ("KeyF", 'f', Some('F')),
            ("KeyG", 'g', Some('G')),
            ("KeyH", 'h', Some('H')),
            ("KeyJ", 'j', Some('J')),
            ("KeyK", 'k', Some('K')),
            ("KeyL", 'l', Some('L')),
            ("Semicolon", ';', Some(':')),
            ("Quote", '\'', Some('"')),
            ("KeyZ", 'z', Some('Z')),
            ("KeyX", 'x', Some('X')),
            ("KeyC", 'c', Some('C')),
            ("KeyV", 'v', Some('V')),
            ("KeyB", 'b', Some('B')),
            ("KeyN", 'n', Some('N')),
            ("KeyM", 'm', Some('M')),
            ("Comma", ',', Some('<')),
            ("Period", '.', Some('>')),
            ("Slash", '/', Some('?')),
            ("Space", ' ', None),
        ],
        LayoutId::EnUk => &[
            ("Backquote", '`', Some('~')),
            ("Digit1", '1', Some('!')),
            ("Digit2", '2', Some('"')),
            ("Digit3", '3', Some('£')),
            ("Digit4", '4', Some('$')),
            ("Digit5", '5', Some('%')),
            ("Digit6", '6', Some('^')),
            ("Digit7", '7', Some('&')),
            ("Digit8", '8', Some('*')),
            ("Digit9", '9', Some('(')),
            ("Digit0", '0', Some(')')),
            ("Minus", '-', Some('_')),
            ("Equal", '=', Some('+')),
            ("KeyQ", 'q', Some('Q')),
            ("KeyW", 'w', Some('W')),
            ("KeyE", 'e', Some('E')),
            ("KeyR", 'r', Some('R')),
            ("KeyT", 't', Some('T')),
            ("KeyY", 'y', Some('Y')),
            ("KeyU", 'u', Some('U')),
            ("KeyI", 'i', Some('I')),
            ("KeyO", 'o', Some('O')),
            ("KeyP", 'p', Some('P')),
            ("BracketLeft", '[', Some('{')),
            ("BracketRight", ']', Some('}')),
            ("Backslash", '#', Some('~')),
            ("KeyA", 'a', Some('A')),
            ("KeyS", 's', Some('S')),
            ("KeyD", 'd', Some('D')),
            ("KeyF", 'f', Some('F')),
            ("KeyG", 'g', Some('G')),
            ("KeyH", 'h', Some('H')),
            ("KeyJ", 'j', Some('J')),
            ("KeyK", 'k', Some('K')),
            ("KeyL", 'l', Some('L')),
            ("Semicolon", ';', Some(':')),
            ("Quote", '\'', Some('@')),
            ("KeyZ", 'z', Some('Z')),
            ("KeyX", 'x', Some('X')),
            ("KeyC", 'c', Some('C')),
            ("KeyV", 'v', Some('V')),
            ("KeyB", 'b', Some('B')),
            ("KeyN", 'n', Some('N')),
            ("KeyM", 'm', Some('M')),
            ("Comma", ',', Some('<')),
            ("Period", '.', Some('>')),
            ("Slash", '/', Some('?')),
            ("Space", ' ', None),
        ],
        LayoutId::EnColemak => &[
            ("Backquote", '`', Some('~')),
            ("Digit1", '1', Some('!')),
            ("Digit2", '2', Some('@')),
            ("Digit3", '3', Some('#')),
            ("Digit4", '4', Some('$')),
            ("Digit5", '5', Some('%')),
            ("Digit6", '6', Some('^')),
            ("Digit7", '7', Some('&')),
            ("Digit8", '8', Some('*')),
            ("Digit9", '9', Some('(')),
            ("Digit0", '0', Some(')')),
            ("Minus", '-', Some('_')),
            ("Equal", '=', Some('+')),
            ("KeyQ", 'q', Some('Q')),
            ("KeyW", 'w', Some('W')),
            ("KeyE", 'f', Some('F')),
            ("KeyR", 'p', Some('P')),
            ("KeyT", 'g', Some('G')),
            ("KeyY", 'j', Some('J')),
            ("KeyU", 'l', Some('L')),
            ("KeyI", 'u', Some('U')),
            ("KeyO", 'y', Some('Y')),
            ("KeyP", ';', Some(':')),
            ("BracketLeft", '[', Some('{')),
            ("BracketRight", ']', Some('}')),
            ("Backslash", '\\', Some('|')),
            ("KeyA", 'a', Some('A')),
            ("KeyS", 'r', Some('R')),
            ("KeyD", 's', Some('S')),
            ("KeyF", 't', Some('T')),
            ("KeyG", 'd', Some('D')),
            ("KeyH", 'h', Some('H')),
            ("KeyJ", 'n', Some('N')),
            ("KeyK", 'e', Some('E')),
            ("KeyL", 'i', Some('I')),
            ("Semicolon", 'o', Some('O')),
            ("Quote", '\'', Some('"')),
            ("KeyZ", 'z', Some('Z')),
            ("KeyX", 'x', Some('X')),
            ("KeyC", 'c', Some('C')),
            ("KeyV", 'v', Some('V')),
            ("KeyB", 'b', Some('B')),
            ("KeyN", 'k', Some('K')),
            ("KeyM", 'm', Some('M')),
            ("Comma", ',', Some('<')),
            ("Period", '.', Some('>')),
            ("Slash", '/', Some('?')),
            ("Space", ' ', None),
        ],
        LayoutId::EnDvorak => &[
            ("Backquote", '`', Some('~')),
            ("Digit1", '1', Some('!')),
            ("Digit2", '2', Some('@')),
            ("Digit3", '3', Some('#')),
            ("Digit4", '4', Some('$')),
            ("Digit5", '5', Some('%')),
            ("Digit6", '6', Some('^')),
            ("Digit7", '7', Some('&')),
            ("Digit8", '8', Some('*')),
            ("Digit9", '9', Some('(')),
            ("Digit0", '0', Some(')')),
            ("Minus", '[', Some('{')),
            ("Equal", ']', Some('}')),
            ("KeyQ", '\'', Some('"')),
            ("KeyW", ',', Some('<')),
            ("KeyE", '.', Some('>')),
            ("KeyR", 'p', Some('P')),
            ("KeyT", 'y', Some('Y')),
            ("KeyY", 'f', Some('F')),
            ("KeyU", 'g', Some('G')),
            ("KeyI", 'c', Some('C')),
            ("KeyO", 'r', Some('R')),
            ("KeyP", 'l', Some('L')),
            ("BracketLeft", '/', Some('?')),
            ("BracketRight", '=', Some('+')),
            ("Backslash", '\\', Some('|')),
            ("KeyA", 'a', Some('A')),
            ("KeyS", 'o', Some('O')),
            ("KeyD", 'e', Some('E')),
            ("KeyF", 'u', Some('U')),
            ("KeyG", 'i', Some('I')),
            ("KeyH", 'd', Some('D')),
            ("KeyJ", 'h', Some('H')),
            ("KeyK", 't', Some('T')),
            ("KeyL", 'n', Some('N')),
            ("Semicolon", 's', Some('S')),
            ("Quote", '-', Some('_')),
            ("KeyZ", ';', Some(':')),
            ("KeyX", 'q', Some('Q')),
            ("KeyC", 'j', Some('J')),
            ("KeyV", 'k', Some('K')),
            ("KeyB", 'x', Some('X')),
            ("KeyN", 'b', Some('B')),
            ("KeyM", 'm', Some('M')),
            ("Comma", 'w', Some('W')),
            ("Period", 'v', Some('V')),
            ("Slash", 'z', Some('Z')),
            ("Space", ' ', None),
        ],
    };

    let map: HashMap<&str, (char, Option<char>)> =
        pairs.iter().map(|&(id, a, b)| (id, (a, b))).collect();
    for k in keys.iter_mut() {
        if let Some(&(a, b)) = map.get(k.id) {
            k.primary = Some(a as u32);
            k.shifted = b.map(|c| c as u32);
        }
    }
}

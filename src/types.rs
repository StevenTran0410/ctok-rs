//! Shared types and constants of the counting kernel.
#![allow(dead_code)]
use rustc_hash::{FxHashMap, FxHashSet};
use std::sync::Mutex;

pub const BOW: char = '\u{fdd0}';
pub const EOW: char = '\u{fdd1}';
pub const PAD: char = '\u{fdd2}';
pub const SHIFT: char = '\u{fdd3}';
pub const CAPS: char = '\u{fdd4}';
pub const HUMAN: char = '\u{fdd5}';
pub const ASSISTANT: char = '\u{fdd6}';

/// Private-use escapes of literal marker codepoints, in the order BOW, EOW, PAD, SHIFT, CAPS, HUMAN, ASSISTANT.
pub const ESCAPES: [(char, char); 7] = [
    (BOW, '\u{e000}'),
    (EOW, '\u{e001}'),
    (PAD, '\u{e002}'),
    (SHIFT, '\u{e003}'),
    (CAPS, '\u{e004}'),
    (HUMAN, '\u{e005}'),
    (ASSISTANT, '\u{e006}'),
];

pub const CONTRACTION_SUFFIXES: [&str; 7] = ["s", "t", "d", "m", "ll", "re", "ve"];

/// A marker glyph (the padding glyph is not one).
pub fn is_marker_glyph(c: char) -> bool {
    matches!(c, BOW | EOW | SHIFT | CAPS | HUMAN | ASSISTANT)
}

/// Undoes the private-use escape of a literal marker codepoint.
pub fn unescape(c: char) -> char {
    for (glyph, esc) in ESCAPES {
        if c == esc {
            return glyph;
        }
    }
    c
}

// character classes (fact `cls`); STRAY is the internal run class of an unattached mark and is never a fact
pub const WORDY: u8 = 0;
pub const HARD: u8 = 1;
pub const DIGIT: u8 = 2;
pub const PUNCT: u8 = 3;
pub const SPACE: u8 = 4;
pub const TURN: u8 = 5;
pub const STRAY: u8 = 6;

// fact `hk`
pub const HK_PUNCT: u8 = 0;
pub const HK_NUMBER: u8 = 1;
pub const HK_LETTER: u8 = 2;

// fact `flags`
pub const F_STRAY: u8 = 1;
pub const F_SEL: u8 = 2;
pub const F_MLP: u8 = 4;
pub const F_DBORDER: u8 = 8;
pub const F_UPPER: u8 = 16;
pub const F_LOWER: u8 = 32;
pub const F_LM: u8 = 64;
/// The character lowercases to itself (only used inside the packed table).
pub const F_LOWSELF: u8 = 128;

/// What the Unicode tables say about one character.
#[derive(Clone, Copy, Debug)]
pub struct CharFacts {
    pub cls: u8,
    pub hk: u8,
    pub flags: u8,
    pub low: [char; 3],
    pub low_n: u8,
}

impl CharFacts {
    pub fn stray(&self) -> bool {
        self.flags & F_STRAY != 0
    }
    pub fn sel(&self) -> bool {
        self.flags & F_SEL != 0
    }
    pub fn mlp(&self) -> bool {
        self.flags & F_MLP != 0
    }
    pub fn dborder(&self) -> bool {
        self.flags & F_DBORDER != 0
    }
    pub fn upper(&self) -> bool {
        self.flags & F_UPPER != 0
    }
    pub fn lower(&self) -> bool {
        self.flags & F_LOWER != 0
    }
    pub fn lm(&self) -> bool {
        self.flags & F_LM != 0
    }
    pub fn low(&self) -> &[char] {
        &self.low[..self.low_n as usize]
    }
}

/// A source of per-character facts. The embedded Unicode tables implement it for every character;
/// a map implements it for the characters it holds (used by the golden-data tests).
pub trait FactSource {
    fn facts(&self, c: char) -> Option<CharFacts>;
}

impl FactSource for FxHashMap<char, CharFacts> {
    fn facts(&self, c: char) -> Option<CharFacts> {
        self.get(&c).copied()
    }
}

/// Family scalars.
#[derive(Clone, Debug)]
pub struct Meta {
    pub message_overhead: u32,
    pub fold_quotes: bool,
    pub allcaps_min: Option<usize>,
    pub frame_bow: bool,
    pub turn_markers: bool,
}

/// Reverse trie: pieces are inserted backwards. Node 0 is the root.
#[derive(Default)]
pub struct Trie {
    child: FxHashMap<u64, u32>,
    term: Vec<bool>,
}

impl Trie {
    pub fn new() -> Trie {
        Trie {
            child: FxHashMap::default(),
            term: vec![false],
        }
    }
    /// Inserts a piece whose characters are already reversed.
    pub fn insert_reversed<I: IntoIterator<Item = char>>(&mut self, rev: I) {
        let mut node = 0u32;
        for c in rev {
            let key = ((node as u64) << 21) | c as u64;
            node = match self.child.get(&key) {
                Some(&n) => n,
                None => {
                    let n = self.term.len() as u32;
                    self.term.push(false);
                    self.child.insert(key, n);
                    n
                }
            };
        }
        self.term[node as usize] = true;
    }
    pub fn insert_piece(&mut self, piece: &str) {
        self.insert_reversed(piece.chars().rev());
    }
    #[inline]
    pub fn get(&self, node: u32, c: char) -> Option<u32> {
        self.child.get(&(((node as u64) << 21) | c as u64)).copied()
    }
    #[inline]
    pub fn is_term(&self, node: u32) -> bool {
        self.term[node as usize]
    }
}

/// One loaded vocabulary family. `unit_pieces`: single-codepoint pieces; `byte_tokens`: byte-floor membership as raw bytes.
pub struct Model {
    pub family: String,
    pub meta: Meta,
    pub trie: Trie,
    pub unit_pieces: FxHashSet<char>,
    pub byte_tokens: FxHashSet<Vec<u8>>,
    /// frame_tail cache: newline count -> tail length
    pub tails: Mutex<FxHashMap<usize, usize>>,
}

impl Model {
    pub fn new(
        family: &str,
        meta: Meta,
        trie: Trie,
        unit_pieces: FxHashSet<char>,
        byte_tokens: FxHashSet<Vec<u8>>,
    ) -> Model {
        Model {
            family: family.to_string(),
            meta,
            trie,
            unit_pieces,
            byte_tokens,
            tails: Mutex::new(FxHashMap::default()),
        }
    }
}

/// A marker glyph costs 1; otherwise the escape is undone, a unit piece costs 1, else the byte floor.
pub fn char_cost(model: &Model, c: char) -> u32 {
    if is_marker_glyph(c) {
        return 1;
    }
    let c = unescape(c);
    if model.unit_pieces.contains(&c) {
        return 1;
    }
    let mut buf = [0u8; 4];
    let bs = c.encode_utf8(&mut buf).as_bytes();
    let mut end = 0usize;
    for i in 1..=bs.len() {
        if model.byte_tokens.contains(&bs[..i]) {
            end = i;
        }
    }
    (if end > 0 { 1 } else { 0 }) + (bs.len() - end) as u32
}

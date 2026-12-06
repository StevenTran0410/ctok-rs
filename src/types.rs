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
/// Open-addressed flat table avoids per-entry hash-map overhead during DP lookups.
pub struct Trie {
    keys: Vec<u64>,
    vals: Vec<u32>,
    mask: usize,
    used: usize,
    term: Vec<bool>,
}

impl Default for Trie {
    fn default() -> Self {
        Self::new()
    }
}

impl Trie {
    // Valid keys pack a u32 node id in bits 21..53 and a Unicode scalar in bits 0..21, so u64::MAX never collides.
    const EMPTY: u64 = u64::MAX;

    pub fn new() -> Trie {
        Trie {
            keys: vec![Self::EMPTY; 1024],
            vals: vec![0; 1024],
            mask: 1023,
            used: 0,
            term: vec![false],
        }
    }

    #[inline]
    fn hash(k: u64) -> usize {
        (k.wrapping_mul(0x9E37_79B9_7F4A_7C15) >> 24) as usize
    }

    fn grow(&mut self) {
        let cap = (self.mask + 1) * 2;
        let ok = std::mem::replace(&mut self.keys, vec![Self::EMPTY; cap]);
        let ov = std::mem::replace(&mut self.vals, vec![0; cap]);
        self.mask = cap - 1;
        for (j, &k) in ok.iter().enumerate() {
            if k == Self::EMPTY {
                continue;
            }
            let mut i = Self::hash(k) & self.mask;
            while self.keys[i] != Self::EMPTY {
                i = (i + 1) & self.mask;
            }
            self.keys[i] = k;
            self.vals[i] = ov[j];
        }
    }

    fn child_or_insert(&mut self, node: u32, c: char) -> u32 {
        let k = ((node as u64) << 21) | (c as u64);
        let mut i = Self::hash(k) & self.mask;
        loop {
            let kk = self.keys[i];
            if kk == k {
                return self.vals[i];
            }
            if kk == Self::EMPTY {
                break;
            }
            i = (i + 1) & self.mask;
        }
        let n = self.term.len() as u32;
        self.term.push(false);
        self.keys[i] = k;
        self.vals[i] = n;
        self.used += 1;
        if self.used * 2 > self.mask + 1 {
            self.grow();
        }
        n
    }

    /// Inserts a piece whose characters are already reversed.
    pub fn insert_reversed<I: IntoIterator<Item = char>>(&mut self, rev: I) {
        let mut node = 0u32;
        for c in rev {
            node = self.child_or_insert(node, c);
        }
        self.term[node as usize] = true;
    }
    pub fn insert_piece(&mut self, piece: &str) {
        self.insert_reversed(piece.chars().rev());
    }
    #[inline]
    pub fn get(&self, node: u32, c: char) -> Option<u32> {
        let k = ((node as u64) << 21) | (c as u64);
        let mut i = Self::hash(k) & self.mask;
        loop {
            let kk = self.keys[i];
            if kk == k {
                return Some(self.vals[i]);
            }
            if kk == Self::EMPTY {
                return None;
            }
            i = (i + 1) & self.mask;
        }
    }
    #[inline]
    pub fn is_term(&self, node: u32) -> bool {
        self.term[node as usize]
    }
}

/// Set of Unicode scalar values stored as a 139 KiB bitmap for O(1) char_cost lookup.
#[derive(Clone)]
pub struct CharSet {
    bits: Vec<u64>,
    count: usize,
}

impl Default for CharSet {
    fn default() -> Self {
        Self::new()
    }
}

impl CharSet {
    pub fn new() -> Self {
        Self {
            bits: vec![0u64; 0x110000 / 64],
            count: 0,
        }
    }
    #[inline]
    pub fn insert(&mut self, c: char) {
        let cp = c as usize;
        let w = &mut self.bits[cp >> 6];
        let m = 1u64 << (cp & 63);
        if (*w & m) == 0 {
            *w |= m;
            self.count += 1;
        }
    }
    #[inline]
    pub fn contains(&self, c: char) -> bool {
        let cp = c as usize;
        cp < 0x110000 && ((self.bits[cp >> 6] >> (cp & 63)) & 1) != 0
    }
    #[inline]
    pub fn len(&self) -> usize {
        self.count
    }
    #[inline]
    pub fn is_empty(&self) -> bool {
        self.count == 0
    }
}

/// Packs up to 4 bytes into a u64 key with length in the upper 32 bits to avoid per-prefix heap Vecs.
#[inline]
pub fn byte_token_key(b: &[u8]) -> u64 {
    debug_assert!(b.len() <= 4);
    let mut lo = 0u32;
    for &c in b {
        lo = (lo << 8) | (c as u32);
    }
    ((b.len() as u64) << 32) | (lo as u64)
}

/// One loaded vocabulary family. `unit_pieces`: single-codepoint pieces; `byte_tokens`: byte-floor membership as packed u64 keys.
pub struct Model {
    pub family: String,
    pub meta: Meta,
    pub trie: Trie,
    pub unit_pieces: CharSet,
    pub byte_tokens: FxHashSet<u64>,
    /// frame_tail cache: newline count -> tail length
    pub tails: Mutex<FxHashMap<usize, usize>>,
}

impl Model {
    pub fn new(family: &str, meta: Meta, trie: Trie, unit_pieces: CharSet, byte_tokens: FxHashSet<u64>) -> Model {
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
    if model.unit_pieces.contains(c) {
        return 1;
    }
    let mut buf = [0u8; 4];
    let bs = c.encode_utf8(&mut buf).as_bytes();
    let mut end = 0usize;
    for i in 1..=bs.len() {
        if model.byte_tokens.contains(&byte_token_key(&bs[..i])) {
            end = i;
        }
    }
    (if end > 0 { 1 } else { 0 }) + (bs.len() - end) as u32
}

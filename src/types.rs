//! Shared types and constants of the counting kernel.
#![allow(dead_code)]
use rustc_hash::{FxHashMap, FxHashSet};
use std::sync::atomic::{AtomicU32, Ordering};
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

/// Packed 16-bit per-character facts matching the Unicode table's stage-2 word layout.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Facts(pub u16);

impl Facts {
    #[inline]
    pub fn pack(cls: u8, hk: u8, flags: u8) -> Self {
        Self((cls as u16 & 7) | ((hk as u16 & 3) << 3) | ((flags as u16) << 5))
    }
    #[inline]
    pub fn cls(self) -> u8 {
        (self.0 & 7) as u8
    }
    #[inline]
    pub fn hk(self) -> u8 {
        ((self.0 >> 3) & 3) as u8
    }
    #[inline]
    pub fn flags(self) -> u8 {
        ((self.0 >> 5) & 0xFF) as u8
    }
    #[inline]
    pub fn stray(self) -> bool {
        self.0 & ((F_STRAY as u16) << 5) != 0
    }
    #[inline]
    pub fn sel(self) -> bool {
        self.0 & ((F_SEL as u16) << 5) != 0
    }
    #[inline]
    pub fn mlp(self) -> bool {
        self.0 & ((F_MLP as u16) << 5) != 0
    }
    #[inline]
    pub fn dborder(self) -> bool {
        self.0 & ((F_DBORDER as u16) << 5) != 0
    }
    #[inline]
    pub fn upper(self) -> bool {
        self.0 & ((F_UPPER as u16) << 5) != 0
    }
    #[inline]
    pub fn lower(self) -> bool {
        self.0 & ((F_LOWER as u16) << 5) != 0
    }
    #[inline]
    pub fn lm(self) -> bool {
        self.0 & ((F_LM as u16) << 5) != 0
    }
    #[inline]
    pub fn lowself(self) -> bool {
        self.0 & ((F_LOWSELF as u16) << 5) != 0
    }
}

/// A source of per-character facts. The embedded Unicode tables implement it for every character;
/// a map implements it for the characters it holds (used by the golden-data tests).
pub trait FactSource {
    fn facts(&self, c: char) -> Option<CharFacts>;
    fn word(&self, c: char) -> Option<u16>;
    fn lowercase(&self, c: char) -> ([char; 3], u8);
}

impl FactSource for FxHashMap<char, CharFacts> {
    fn facts(&self, c: char) -> Option<CharFacts> {
        self.get(&c).copied()
    }
    fn word(&self, c: char) -> Option<u16> {
        let cf = self.get(&c)?;
        let lowself = if cf.low_n == 1 && cf.low[0] == c { F_LOWSELF } else { 0 };
        let flags = (cf.flags & !F_LOWSELF) | lowself;
        Some(Facts::pack(cf.cls, cf.hk, flags).0)
    }
    fn lowercase(&self, c: char) -> ([char; 3], u8) {
        self.get(&c)
            .map(|cf| (cf.low, cf.low_n))
            .unwrap_or(([c, '\0', '\0'], 1))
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
/// Single packed-u64 open-addressed table: (parent << 43) | (codepoint << 22) | (child << 1) | term.
pub struct Trie {
    slots: Vec<u64>,
    mask: usize,
    used: usize,
    nodes: u32,
    // Ordered pairs of neighbouring characters that occur inside some piece; no piece can span any other pair.
    pairs_ascii: [u128; 128],
    pairs_other: FxHashSet<u64>,
}

impl Default for Trie {
    fn default() -> Self {
        Self::new()
    }
}

impl Trie {
    // Valid codepoints are < 0x110000 (< 2^21), so bits 22..43 are never all 1s and u64::MAX is safe as EMPTY.
    const EMPTY: u64 = u64::MAX;
    const MAX_NODES: u32 = 1 << 21;
    const NODE_MASK: u64 = (1 << 21) - 1;
    const CHILD_MASK: u64 = (1 << 22) - 1;

    pub fn new() -> Trie {
        Trie {
            slots: vec![Self::EMPTY; 1024],
            mask: 1023,
            used: 0,
            nodes: 1,
            pairs_ascii: [0; 128],
            pairs_other: FxHashSet::default(),
        }
    }

    pub fn memory_bytes(&self) -> usize {
        self.slots.capacity() * std::mem::size_of::<u64>()
            + std::mem::size_of_val(&self.pairs_ascii)
            + self.pairs_other.capacity() * std::mem::size_of::<u64>()
    }

    #[inline]
    fn hash(k: u64) -> usize {
        (k.wrapping_mul(0x9E37_79B9_7F4A_7C15) >> 24) as usize
    }

    fn grow(&mut self) {
        let cap = (self.mask + 1) * 2;
        let old = std::mem::replace(&mut self.slots, vec![Self::EMPTY; cap]);
        self.mask = cap - 1;
        for slot in old {
            if slot == Self::EMPTY {
                continue;
            }
            let mut i = Self::hash(slot >> 22) & self.mask;
            while self.slots[i] != Self::EMPTY {
                i = (i + 1) & self.mask;
            }
            self.slots[i] = slot;
        }
    }

    fn child_or_insert(&mut self, node: u32, c: char, is_term: bool) -> u32 {
        let k = ((node as u64) << 21) | (c as u64);
        let mut i = Self::hash(k) & self.mask;
        loop {
            let slot = self.slots[i];
            if (slot >> 22) == k {
                if is_term {
                    self.slots[i] = slot | 1;
                }
                return ((slot >> 1) & Self::NODE_MASK) as u32;
            }
            if slot == Self::EMPTY {
                break;
            }
            i = (i + 1) & self.mask;
        }
        assert!(self.nodes + 1 < Self::MAX_NODES, "trie node count exceeds 2^21");
        let n = self.nodes;
        self.nodes = n + 1;
        self.slots[i] = (k << 22) | ((n as u64) << 1) | (is_term as u64);
        self.used += 1;
        if self.used * 2 > self.mask + 1 {
            self.grow();
        }
        n
    }

    /// Inserts a piece whose characters are already reversed.
    pub fn insert_reversed<I: IntoIterator<Item = char>>(&mut self, rev: I) {
        let mut it = rev.into_iter().peekable();
        let mut node = 0u32;
        let mut after: Option<char> = None; // the character that follows the current one in the piece
        while let Some(c) = it.next() {
            if let Some(next) = after {
                self.add_pair(c, next);
            }
            after = Some(c);
            node = self.child_or_insert(node, c, it.peek().is_none());
        }
    }

    fn add_pair(&mut self, left: char, right: char) {
        if left.is_ascii() && right.is_ascii() {
            self.pairs_ascii[left as usize] |= 1u128 << (right as u32);
        } else {
            self.pairs_other.insert(((left as u64) << 21) | right as u64);
        }
    }

    /// Whether the right character directly after the left one occurs inside some piece. When it does not,
    /// no piece spans the two, so the text can be cut between them and the halves tiled independently.
    #[inline]
    pub fn pair_spans(&self, left: char, right: char) -> bool {
        if left.is_ascii() && right.is_ascii() {
            (self.pairs_ascii[left as usize] >> (right as u32)) & 1 != 0
        } else {
            self.pairs_other.contains(&(((left as u64) << 21) | right as u64))
        }
    }
    pub fn insert_piece(&mut self, piece: &str) {
        self.insert_reversed(piece.chars().rev());
    }
    /// Looks up `(node, c)` in one probe, returning packed `(child_id << 1) | term_flag`, or `0` on miss.
    #[inline]
    pub fn get(&self, node: u32, c: char) -> u32 {
        let k = ((node as u64) << 21) | (c as u64);
        let mut i = Self::hash(k) & self.mask;
        loop {
            let slot = self.slots[i];
            if (slot >> 22) == k {
                return (slot & Self::CHILD_MASK) as u32;
            }
            if slot == Self::EMPTY {
                return 0;
            }
            i = (i + 1) & self.mask;
        }
    }
    #[inline]
    pub fn step(&self, node: u32, c: char) -> Option<(u32, bool)> {
        let packed = self.get(node, c);
        if packed == 0 {
            None
        } else {
            Some((packed >> 1, (packed & 1) != 0))
        }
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
    pub fn memory_bytes(&self) -> usize {
        self.bits.capacity() * std::mem::size_of::<u64>()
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
    /// Process-unique and never reused, so the per-thread segment cache cannot serve one model's entries to another.
    pub id: u32,
    pub family: String,
    pub meta: Meta,
    pub trie: Trie,
    pub unit_pieces: CharSet,
    pub byte_tokens: FxHashSet<u64>,
    /// frame_tail cache: newline count -> tail length
    pub tails: Mutex<FxHashMap<usize, usize>>,
}

impl Model {
    /// Heap bytes held by the trie, the character set, the byte-token set and the frame-tail cache.
    pub fn memory_bytes(&self) -> usize {
        const TAIL_ENTRY: usize = std::mem::size_of::<(usize, usize)>();
        self.trie.memory_bytes()
            + self.unit_pieces.memory_bytes()
            + self.byte_tokens.capacity() * std::mem::size_of::<u64>()
            + self.tails.lock().map_or(0, |t| t.capacity() * TAIL_ENTRY)
    }

    pub fn new(family: &str, meta: Meta, trie: Trie, unit_pieces: CharSet, byte_tokens: FxHashSet<u64>) -> Model {
        static NEXT_ID: AtomicU32 = AtomicU32::new(1);
        let id = NEXT_ID.fetch_add(1, Ordering::Relaxed);
        assert!(id != 0, "model ids exhausted");
        Model {
            id,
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

#[cfg(test)]
mod tests {
    use super::*;

    fn contains(trie: &Trie, piece: &str) -> bool {
        let mut node = 0u32;
        let mut term = false;
        for c in piece.chars().rev() {
            match trie.step(node, c) {
                Some((next, is_term)) => {
                    node = next;
                    term = is_term;
                }
                None => return false,
            }
        }
        term
    }

    #[test]
    fn trie_packed_slots_and_grow() {
        let mut trie = Trie::new();
        assert_eq!(trie.get(0, 'a'), 0);
        assert_eq!(trie.step(0, 'a'), None);
        assert!(!contains(&trie, ""));

        trie.insert_piece("abc");
        assert!(contains(&trie, "abc"));
        assert!(!contains(&trie, "bc"));
        // Marking an existing child terminal after insertion.
        trie.insert_piece("bc");
        assert!(contains(&trie, "bc"));
        assert!(contains(&trie, "abc"));

        // Boundary codepoints and grow past initial capacity (1024).
        trie.insert_piece("\0\u{10FFFF}");
        assert!(contains(&trie, "\0\u{10FFFF}"));
        for i in 0..700u32 {
            let c = char::from_u32(0x100 + i).unwrap();
            trie.insert_piece(&format!("p{c}"));
        }
        assert!(contains(&trie, "abc"));
        assert!(contains(&trie, "bc"));
        assert!(contains(&trie, "\0\u{10FFFF}"));
        for i in 0..700u32 {
            let c = char::from_u32(0x100 + i).unwrap();
            assert!(contains(&trie, &format!("p{c}")));
        }
    }
}

//! Unicode facts frozen from the reference implementation (see `tools/gen_unicode_tables.py`):
//! per-character classes and flags, lowercase mappings, and the canonical (NFC) data.
use crate::types::{CharFacts, FactSource, Facts, F_LOWSELF};
use std::borrow::Cow;
use std::sync::OnceLock;

static BLOB: &[u8] = include_bytes!("../data/unicode_tables.bin");
const MAGIC: &[u8; 8] = b"CTOKUNI1";
const PLAIN_BIT: u16 = 1 << 13;

const S_BASE: u32 = 0xAC00;
const L_BASE: u32 = 0x1100;
const V_BASE: u32 = 0x1161;
const T_BASE: u32 = 0x11A7;
const L_COUNT: u32 = 19;
const V_COUNT: u32 = 21;
const T_COUNT: u32 = 28;
const N_COUNT: u32 = V_COUNT * T_COUNT;
const S_COUNT: u32 = L_COUNT * N_COUNT;

pub struct Tables {
    ascii_words: [u16; 128],
    stage1: Vec<u16>,
    stage2: Vec<u16>,
    /// (codepoint, lowercase length, lowercase chars)
    low: Vec<(u32, u8, [char; 3])>,
    ccc: Vec<(u32, u32, u8)>,
    decomp: Vec<(u32, u32, u32)>,
    pool: Vec<char>,
    comp: Vec<(u32, u32, u32)>,
    meta: String,
}

struct Reader<'a> {
    b: &'a [u8],
    pos: usize,
}

impl Reader<'_> {
    fn u16(&mut self) -> u16 {
        let v = u16::from_le_bytes([self.b[self.pos], self.b[self.pos + 1]]);
        self.pos += 2;
        v
    }
    fn u32(&mut self) -> u32 {
        let v = u32::from_le_bytes(self.b[self.pos..self.pos + 4].try_into().unwrap());
        self.pos += 4;
        v
    }
    fn chr(&mut self) -> char {
        char::from_u32(self.u32()).unwrap_or('\0')
    }
}

fn parse() -> Tables {
    assert!(BLOB.starts_with(MAGIC), "corrupt unicode_tables.bin");
    let mut r = Reader {
        b: BLOB,
        pos: MAGIC.len(),
    };
    let meta_len = r.u32() as usize;
    let meta = String::from_utf8_lossy(&BLOB[r.pos..r.pos + meta_len]).into_owned();
    r.pos += meta_len;
    let n1 = r.u32() as usize;
    let nblocks = r.u32() as usize;
    let stage1: Vec<u16> = (0..n1).map(|_| r.u16()).collect();
    let stage2: Vec<u16> = (0..nblocks * 256).map(|_| r.u16()).collect();
    let mut ascii_words = [0u16; 128];
    let block0 = stage1[0] as usize;
    ascii_words.copy_from_slice(&stage2[(block0 << 8)..(block0 << 8) + 128]);
    let n = r.u32();
    let low = (0..n)
        .map(|_| {
            let cp = r.u32();
            let len = r.u32() as u8;
            let chars = [r.chr(), r.chr(), r.chr()];
            (cp, len, chars)
        })
        .collect();
    let n = r.u32();
    let ccc = (0..n).map(|_| (r.u32(), r.u32(), r.u32() as u8)).collect();
    let n = r.u32();
    let decomp = (0..n).map(|_| (r.u32(), r.u32(), r.u32())).collect();
    let n = r.u32();
    let pool = (0..n).map(|_| r.chr()).collect();
    let n = r.u32();
    let comp = (0..n).map(|_| (r.u32(), r.u32(), r.u32())).collect();
    assert_eq!(r.pos, BLOB.len(), "corrupt unicode_tables.bin");
    Tables {
        ascii_words,
        stage1,
        stage2,
        low,
        ccc,
        decomp,
        pool,
        comp,
        meta,
    }
}

/// The process-wide tables, parsed on first use.
pub fn tables() -> &'static Tables {
    static T: OnceLock<Tables> = OnceLock::new();
    T.get_or_init(parse)
}

impl Tables {
    /// JSON text naming the interpreter, `unicodedata` and `regex` versions the tables were frozen from.
    pub fn provenance(&self) -> &str {
        &self.meta
    }

    #[inline]
    fn word(&self, c: char) -> u16 {
        let cp = c as usize;
        if cp < 128 {
            return self.ascii_words[cp];
        }
        let block = self.stage1[cp >> 8] as usize;
        self.stage2[(block << 8) | (cp & 0xFF)]
    }

    #[inline]
    fn is_plain(&self, c: char) -> bool {
        self.word(c) & PLAIN_BIT != 0
    }

    fn lowercase(&self, c: char) -> ([char; 3], u8) {
        let cp = c as u32;
        match self.low.binary_search_by_key(&cp, |r| r.0) {
            Ok(i) => (self.low[i].2, self.low[i].1),
            Err(_) => ([c, '\0', '\0'], 1),
        }
    }

    pub fn ccc(&self, c: char) -> u8 {
        let cp = c as u32;
        if cp < 0x300 {
            return 0;
        }
        let i = self.ccc.partition_point(|r| r.1 < cp);
        match self.ccc.get(i) {
            Some(r) if r.0 <= cp => r.2,
            _ => 0,
        }
    }

    fn decompose_into(&self, c: char, out: &mut Vec<char>) {
        let cp = c as u32;
        if (S_BASE..S_BASE + S_COUNT).contains(&cp) {
            let s = cp - S_BASE;
            out.push(char::from_u32(L_BASE + s / N_COUNT).unwrap());
            out.push(char::from_u32(V_BASE + (s % N_COUNT) / T_COUNT).unwrap());
            let t = s % T_COUNT;
            if t != 0 {
                out.push(char::from_u32(T_BASE + t).unwrap());
            }
            return;
        }
        if cp >= 0xC0 {
            if let Ok(i) = self.decomp.binary_search_by_key(&cp, |r| r.0) {
                let (_, off, len) = self.decomp[i];
                out.extend_from_slice(&self.pool[off as usize..(off + len) as usize]);
                return;
            }
        }
        out.push(c);
    }

    #[allow(clippy::manual_is_multiple_of)]
    fn compose_pair(&self, a: char, b: char) -> Option<char> {
        let (a, b) = (a as u32, b as u32);
        if (L_BASE..L_BASE + L_COUNT).contains(&a) && (V_BASE..V_BASE + V_COUNT).contains(&b) {
            return char::from_u32(S_BASE + ((a - L_BASE) * V_COUNT + (b - V_BASE)) * T_COUNT);
        }
        if (S_BASE..S_BASE + S_COUNT).contains(&a) && (a - S_BASE) % T_COUNT == 0 && b > T_BASE && b < T_BASE + T_COUNT
        {
            return char::from_u32(a + (b - T_BASE));
        }
        let i = self.comp.binary_search_by(|r| (r.0, r.1).cmp(&(a, b))).ok()?;
        char::from_u32(self.comp[i].2)
    }

    fn is_all_plain(&self, s: &str) -> bool {
        if s.is_ascii() {
            return true;
        }
        let bytes = s.as_bytes();
        let mut i = 0;
        while i < bytes.len() {
            // Every ASCII byte has PLAIN_BIT set, so skip pure-ASCII 8-byte chunks without table lookups.
            if i + 8 <= bytes.len() {
                let w = u64::from_le_bytes(bytes[i..i + 8].try_into().unwrap());
                if (w & 0x8080_8080_8080_8080) == 0 {
                    i += 8;
                    continue;
                }
            }
            if bytes[i] < 0x80 {
                i += 1;
                continue;
            }
            let c = s[i..].chars().next().unwrap();
            if !self.is_plain(c) {
                return false;
            }
            i += c.len_utf8();
        }
        true
    }

    /// Unicode NFC of `s`, identical to `unicodedata.normalize("NFC", s)` of the host the tables came from.
    pub fn nfc<'a>(&self, s: &'a str) -> Cow<'a, str> {
        if self.is_all_plain(s) {
            return Cow::Borrowed(s);
        }
        let mut buf: Vec<char> = Vec::with_capacity(s.len());
        for c in s.chars() {
            self.decompose_into(c, &mut buf);
        }
        // canonical ordering: stable sort of each run of non-starters by combining class
        let mut i = 0;
        while i < buf.len() {
            if self.ccc(buf[i]) == 0 {
                i += 1;
                continue;
            }
            let mut j = i;
            while j < buf.len() && self.ccc(buf[j]) != 0 {
                j += 1;
            }
            buf[i..j].sort_by_key(|&c| self.ccc(c));
            i = j;
        }
        // canonical composition
        let mut out: Vec<char> = Vec::with_capacity(buf.len());
        let mut starter: Option<usize> = None;
        let mut last_ccc: i32 = -1;
        for &c in &buf {
            let cc = self.ccc(c) as i32;
            if let Some(si) = starter {
                let blocked = last_ccc != -1 && (last_ccc == 0 || last_ccc >= cc);
                if !blocked {
                    if let Some(comp) = self.compose_pair(out[si], c) {
                        out[si] = comp;
                        continue;
                    }
                }
            }
            if cc == 0 {
                starter = Some(out.len());
                last_ccc = -1;
            } else {
                last_ccc = cc;
            }
            out.push(c);
        }
        Cow::Owned(out.into_iter().collect())
    }
}

impl FactSource for Tables {
    #[inline]
    fn facts(&self, c: char) -> Option<CharFacts> {
        let f = Facts(Tables::word(self, c));
        let (low, low_n) = if f.lowself() {
            ([c, '\0', '\0'], 1)
        } else {
            Tables::lowercase(self, c)
        };
        Some(CharFacts {
            cls: f.cls(),
            hk: f.hk(),
            flags: f.flags() & !F_LOWSELF,
            low,
            low_n,
        })
    }

    #[inline]
    fn word(&self, c: char) -> Option<u16> {
        Some(Tables::word(self, c))
    }

    #[inline]
    fn lowercase(&self, c: char) -> ([char; 3], u8) {
        Tables::lowercase(self, c)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ascii_fast_path_and_lowself_match_all_chars() {
        let t = tables();
        for c in '\0'..=char::MAX {
            let cp = c as usize;
            let two_stage = t.stage2[((t.stage1[cp >> 8] as usize) << 8) | (cp & 0xFF)];
            assert_eq!(Tables::word(t, c), two_stage, "word mismatch at U+{cp:04X}");
            let f = Facts(two_stage);
            let cf = FactSource::facts(t, c).unwrap();
            assert_eq!(
                (f.cls(), f.hk(), f.flags() & !F_LOWSELF),
                (cf.cls, cf.hk, cf.flags),
                "flags mismatch at U+{cp:04X}"
            );
            let (low, low_n) = if f.lowself() {
                ([c, '\0', '\0'], 1)
            } else {
                FactSource::lowercase(t, c)
            };
            assert_eq!(&low[..low_n as usize], cf.low(), "lowercase mismatch at U+{cp:04X}");
        }
    }
}

#[cfg(test)]
mod plain_tests {
    use super::*;

    #[test]
    fn ascii_all_plain() {
        let t = tables();
        for b in 0u8..128 {
            assert!(t.is_plain(b as char), "ASCII byte {b:#04x} is not plain");
        }
    }

    #[test]
    fn is_all_plain_matches_char_loop() {
        let t = tables();
        let mut samples = vec![
            String::new(),
            "a".to_string(),
            "a".repeat(7),
            "a".repeat(8),
            "a".repeat(9),
            "a".repeat(64),
            "e\u{301}".to_string(),
            "abcdefgh\u{301}ijklmnop".to_string(),
            "abcdefg\u{301}ijklmnop".to_string(),
            "\u{e9}".repeat(5),
            "\u{1100}\u{1161}\u{11a8}".to_string(),
        ];
        for pad in 0..17 {
            let prefix = "x".repeat(pad);
            samples.push(format!("{prefix}\u{e9}abcdefghi"));
            samples.push(format!("{prefix}e\u{301}abcdefghi"));
            samples.push(format!("{prefix}\u{1F600}abcdefgh"));
        }
        for s in &samples {
            let expected = s.chars().all(|c| t.is_plain(c));
            assert_eq!(t.is_all_plain(s), expected, "mismatch for {s:?}");
            let cow = t.nfc(s);
            if expected {
                assert!(matches!(cow, Cow::Borrowed(_)));
            }
        }
    }
}

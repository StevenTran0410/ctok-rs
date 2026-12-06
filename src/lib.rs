//! # ctok-rs
//!
//! An exact Rust port of the token counter of [ctok](https://github.com/sanderland/ctok) 1.4.0, an
//! offline reconstruction of Claude's token counts. For every input string it returns the same
//! number as `ctok.token_count(text, version)`.
//!
//! This crate is an unofficial port. It is not affiliated with Anthropic or with the ctok author.
//!
//! ```
//! use ctok_rs::{token_count, TokenCounter, Family};
//!
//! // One-shot, with a process-wide cache of the loaded vocabularies.
//! assert_eq!(token_count("hello, world", "3.0").unwrap(), 10);
//!
//! // Or hold a counter yourself.
//! let counter = TokenCounter::new(Family::V4_8).unwrap();
//! assert_eq!(counter.count("hello, world"), 10);
//! assert_eq!(counter.count_batch(&["a", "b c"]).len(), 2);
//! ```
//!
//! Counting needs no network access: the vocabularies and the Unicode tables are embedded in the crate.

mod error;
mod pins;
mod prepare;
mod stream;
mod tile;
mod types;
mod unicode;
mod vocab;

pub use error::Error;
pub use pins::{PIECES_V3_SHA256, PIECES_V4_7_SHA256, UPSTREAM_CTOK_VERSION};

use sha2::{Digest, Sha256};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::OnceLock;
use types::{CharFacts, Model};

/// A batch smaller than this many UTF-8 bytes is counted on the calling thread: spawning costs more.
pub const PARALLEL_MIN_BYTES: usize = 64 * 1024;
// Work is handed out in chunks of about this many bytes, so tiny texts share one atomic step.
const CHUNK_BYTES: usize = 16 * 1024;

static PIECES_V3: &[u8] = include_bytes!("../data/pieces_v3.json");
static PIECES_V4_7: &[u8] = include_bytes!("../data/pieces_v4_7.json");

/// A reconstructed tokenizer generation.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Family {
    /// Versions 3.0 up to (not including) 4.7: Claude 3 through Opus 4.6.
    V3,
    /// Versions 4.7 up to (not including) 4.8.
    V4_7,
    /// Versions 4.8 and later: the v4.7 vocabulary under a six-token, bow-less frame.
    V4_8,
}

impl Family {
    /// Routes a requested version string such as `"4.7"` to a family, exactly as ctok does.
    /// Components are compared as integers (`"4.10"` is after `"4.9"`) and a missing component is zero.
    pub fn from_version(version: &str) -> Result<Family, Error> {
        let unknown = || Error::UnknownVersion(version.to_string());
        let mut parts: Vec<i128> = Vec::new();
        for part in version.split('.') {
            parts.push(parse_component(part).ok_or_else(unknown)?);
        }
        let at_least = |base: &[i128]| {
            let n = parts.len().max(base.len());
            for i in 0..n {
                let (a, b) = (parts.get(i).copied().unwrap_or(0), base.get(i).copied().unwrap_or(0));
                if a != b {
                    return a > b;
                }
            }
            true
        };
        if at_least(&[4, 8]) {
            Ok(Family::V4_8)
        } else if at_least(&[4, 7]) {
            Ok(Family::V4_7)
        } else if at_least(&[3, 0]) {
            Ok(Family::V3)
        } else {
            Err(unknown())
        }
    }

    /// The family name used by ctok: `"v3"`, `"v4.7"` or `"v4.8"`.
    pub fn name(self) -> &'static str {
        match self {
            Family::V3 => "v3",
            Family::V4_7 => "v4.7",
            Family::V4_8 => "v4.8",
        }
    }

    fn vocabulary(self) -> (&'static [u8], &'static str) {
        match self {
            Family::V3 => (PIECES_V3, PIECES_V3_SHA256),
            Family::V4_7 | Family::V4_8 => (PIECES_V4_7, PIECES_V4_7_SHA256),
        }
    }
}

/// An integer as Python's `int()` reads it: surrounding whitespace, an optional sign, digits with
/// single underscores between them. Out-of-range values saturate.
fn parse_component(s: &str) -> Option<i128> {
    let s = s.trim();
    let (neg, digits) = match s.as_bytes().first()? {
        b'+' => (false, &s[1..]),
        b'-' => (true, &s[1..]),
        _ => (false, s),
    };
    let bytes = digits.as_bytes();
    if bytes.is_empty() || bytes[0] == b'_' || bytes[bytes.len() - 1] == b'_' || digits.contains("__") {
        return None;
    }
    let mut value: i128 = 0;
    for &b in bytes {
        match b {
            b'0'..=b'9' => value = value.saturating_mul(10).saturating_add((b - b'0') as i128),
            b'_' => {}
            _ => return None,
        }
    }
    Some(if neg { -value } else { value })
}

/// A loaded vocabulary family that counts tokens. Cheap to share between threads.
pub struct TokenCounter {
    family: Family,
    model: Model,
}

impl TokenCounter {
    /// Loads the family's embedded vocabulary. The vocabulary bytes are checked against their pinned
    /// SHA-256 first, so a modified or corrupted vocabulary is an [`Error::Vocabulary`], never a wrong count.
    pub fn new(family: Family) -> Result<TokenCounter, Error> {
        let (bytes, pin) = family.vocabulary();
        let digest = hex(&Sha256::digest(bytes));
        if digest != pin {
            return Err(Error::Vocabulary(format!(
                "embedded vocabulary for {} has sha256 {digest}, expected {pin}",
                family.name()
            )));
        }
        let model = vocab::build_model(family.name(), bytes).map_err(Error::Vocabulary)?;
        Ok(TokenCounter { family, model })
    }

    /// Loads the family that serves `version` (see [`Family::from_version`]).
    pub fn for_version(version: &str) -> Result<TokenCounter, Error> {
        TokenCounter::new(Family::from_version(version)?)
    }

    pub fn family(&self) -> Family {
        self.family
    }

    /// The fixed token cost of a single user message frame in this family.
    pub fn message_overhead(&self) -> usize {
        self.model.meta.message_overhead as usize
    }

    /// Heap bytes this counter holds for its vocabulary: the trie, the character sets and the frame-tail
    /// cache. The embedded piece list and the process-wide Unicode tables are not included.
    pub fn memory_bytes(&self) -> usize {
        self.model.memory_bytes()
    }

    #[cfg(test)]
    pub(crate) fn model(&self) -> &Model {
        &self.model
    }

    /// The token count of `text` as a single user message; equals `ctok.token_count(text, version)`.
    pub fn count(&self, text: &str) -> usize {
        let tables = unicode::tables();
        let norm = prepare::prepare(tables, text, &self.model.meta);
        let body = tile::count_text(&self.model, tables, &norm, text.starts_with(' '))
            .expect("the embedded tables cover every character");
        body as usize + self.message_overhead()
    }

    /// Counts every text of `texts`, in order, on the calling thread.
    pub fn count_batch<S: AsRef<str>>(&self, texts: &[S]) -> Vec<usize> {
        texts.iter().map(|t| self.count(t.as_ref())).collect()
    }

    /// Counts every text of `texts`, in order, on up to `threads` threads (0 = all cores, 1 = the
    /// calling thread). Batches under [`PARALLEL_MIN_BYTES`] bytes stay on the calling thread.
    /// The counts equal [`TokenCounter::count_batch`] exactly.
    pub fn count_batch_threads<S: AsRef<str> + Sync>(&self, texts: &[S], threads: usize) -> Vec<usize> {
        let threads = if threads == 0 {
            std::thread::available_parallelism().map_or(1, |n| n.get())
        } else {
            threads
        };
        let total: usize = texts.iter().map(|t| t.as_ref().len()).sum();
        if threads < 2 || texts.len() < 2 || total < PARALLEL_MIN_BYTES {
            return self.count_batch(texts);
        }

        // Chunks of about CHUNK_BYTES bytes; a text bigger than that is a chunk of its own.
        let mut bounds: Vec<usize> = vec![0];
        let mut acc = 0usize;
        for (i, t) in texts.iter().enumerate() {
            acc += t.as_ref().len();
            if acc >= CHUNK_BYTES {
                bounds.push(i + 1);
                acc = 0;
            }
        }
        if *bounds.last().unwrap() != texts.len() {
            bounds.push(texts.len());
        }
        let chunks = bounds.len() - 1;
        let workers = threads.min(chunks);
        if workers < 2 {
            return self.count_batch(texts);
        }

        // Biggest chunks first, so a huge text never starts last and leaves the other workers idle.
        let mut order: Vec<usize> = (0..chunks).collect();
        let bytes = |c: usize| {
            texts[bounds[c]..bounds[c + 1]]
                .iter()
                .map(|t| t.as_ref().len())
                .sum::<usize>()
        };
        order.sort_by_cached_key(|&c| std::cmp::Reverse(bytes(c)));

        let cursor = AtomicUsize::new(0);
        let work = || {
            let mut done: Vec<(usize, Vec<usize>)> = Vec::new();
            loop {
                let next = cursor.fetch_add(1, Ordering::Relaxed);
                if next >= chunks {
                    break;
                }
                let c = order[next];
                let part = &texts[bounds[c]..bounds[c + 1]];
                done.push((c, part.iter().map(|t| self.count(t.as_ref())).collect()));
            }
            done
        };
        let mut by_chunk: Vec<Vec<usize>> = vec![Vec::new(); chunks];
        std::thread::scope(|scope| {
            let handles: Vec<_> = (1..workers).map(|_| scope.spawn(work)).collect();
            let mut results = vec![work()];
            for h in handles {
                results.push(h.join().unwrap_or_else(|e| std::panic::resume_unwind(e)));
            }
            for (c, counts) in results.into_iter().flatten() {
                by_chunk[c] = counts;
            }
        });
        by_chunk.concat()
    }

    /// The model's text normalization: NFC plus the family's quote folding; equals `ctok.normalize`.
    pub fn normalize(&self, text: &str) -> String {
        prepare::normalize(unicode::tables(), text, self.model.meta.fold_quotes)
    }

    /// The marked stream that the tiler tiles, in the public notation (`⟨bow⟩the⟨eow⟩`); equals `ctok.marked_stream`.
    pub fn marked_stream(&self, text: &str) -> String {
        let tables = unicode::tables();
        let norm = prepare::prepare(tables, text, &self.model.meta);
        let chars: Vec<char> = norm.chars().collect();
        let stream = stream::stream_norm(&self.model.meta, tables, &chars, text.starts_with(' '))
            .expect("the embedded tables cover every character");
        render_marked(&stream)
    }
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

fn escape_bytes(c: char, out: &mut String) {
    let mut buf = [0u8; 4];
    for b in c.encode_utf8(&mut buf).bytes() {
        out.push_str(&format!("\u{27e8}0x{b:02X}\u{27e9}"));
    }
}

fn render_marked(stream: &[char]) -> String {
    let mut out = String::with_capacity(stream.len() * 2);
    for &c in stream {
        if let Some(&(glyph, _)) = types::ESCAPES.iter().find(|&&(_, esc)| esc == c) {
            escape_bytes(glyph, &mut out);
            continue;
        }
        match c {
            types::BOW => out.push_str("\u{27e8}bow\u{27e9}"),
            types::EOW => out.push_str("\u{27e8}eow\u{27e9}"),
            types::PAD => out.push_str("\u{27e8}pad\u{27e9}"),
            types::SHIFT => out.push_str("\u{27e8}shift\u{27e9}"),
            types::CAPS => out.push_str("\u{27e8}caps\u{27e9}"),
            types::HUMAN => out.push_str("\u{27e8}human\u{27e9}"),
            types::ASSISTANT => out.push_str("\u{27e8}assistant\u{27e9}"),
            '\u{27e8}' | '\u{27e9}' => escape_bytes(c, &mut out),
            _ => out.push(c),
        }
    }
    out
}

/// The process-wide counter of `family`, loaded on first use.
pub fn counter(family: Family) -> Result<&'static TokenCounter, Error> {
    static SLOTS: [OnceLock<Result<TokenCounter, Error>>; 3] = [OnceLock::new(), OnceLock::new(), OnceLock::new()];
    let slot = match family {
        Family::V3 => &SLOTS[0],
        Family::V4_7 => &SLOTS[1],
        Family::V4_8 => &SLOTS[2],
    };
    slot.get_or_init(|| TokenCounter::new(family))
        .as_ref()
        .map_err(Clone::clone)
}

/// The token count of `text` for the tokenizer `version` ("3.0", "4.7", "4.8", ...); equals
/// `ctok.token_count(text, version)`. Vocabularies are loaded once per process.
pub fn token_count(text: &str, version: &str) -> Result<usize, Error> {
    Ok(counter(Family::from_version(version)?)?.count(text))
}

/// Counts every text of `texts` for the tokenizer `version`.
pub fn token_counts<S: AsRef<str>>(texts: &[S], version: &str) -> Result<Vec<usize>, Error> {
    Ok(counter(Family::from_version(version)?)?.count_batch(texts))
}

/// Counts every text of `texts` for `version` on up to `threads` threads (0 = all cores, 1 = this thread).
pub fn token_counts_threads<S: AsRef<str> + Sync>(
    texts: &[S],
    version: &str,
    threads: usize,
) -> Result<Vec<usize>, Error> {
    Ok(counter(Family::from_version(version)?)?.count_batch_threads(texts, threads))
}

/// Heap bytes held by the loaded vocabulary that serves `version` (see [`TokenCounter::memory_bytes`]).
pub fn memory_bytes(version: &str) -> Result<usize, Error> {
    Ok(counter(Family::from_version(version)?)?.memory_bytes())
}

/// JSON text naming the Python, `unicodedata` and `regex` versions the embedded Unicode tables were frozen from.
pub fn unicode_provenance() -> &'static str {
    unicode::tables().provenance()
}

#[cfg(feature = "python")]
mod python;

#[allow(dead_code)]
fn _assert_send_sync() {
    fn check<T: Send + Sync>() {}
    check::<TokenCounter>();
    let _ = std::mem::size_of::<CharFacts>();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn version_routing() {
        let cases = [
            ("3.0", Family::V3),
            ("3", Family::V3),
            ("4.6", Family::V3),
            ("4.6.9", Family::V3),
            ("4.7", Family::V4_7),
            ("4.7.1", Family::V4_7),
            ("4.8", Family::V4_8),
            ("4.10", Family::V4_8),
            ("5", Family::V4_8),
            ("5.0", Family::V4_8),
            (" 4.7 ", Family::V4_7),
            ("4_0.7", Family::V4_8),
        ];
        for (v, fam) in cases {
            assert_eq!(Family::from_version(v).unwrap(), fam, "{v:?}");
        }
        for bad in ["", "2.9", "abc", "4.", ".7", "4..7", "-1", "4.x", "4__0"] {
            assert!(Family::from_version(bad).is_err(), "{bad:?}");
        }
    }

    #[test]
    fn known_counts() {
        assert_eq!(token_count("", "3.0").unwrap(), 8);
        assert_eq!(token_count("", "4.7").unwrap(), 12);
        assert_eq!(token_count("", "4.8").unwrap(), 6);
        assert_eq!(token_count("hello, world", "3.0").unwrap(), 10);
        assert_eq!(token_count("hello, world", "4.7").unwrap(), 15);
        assert_eq!(token_count("hello, world", "4.8").unwrap(), 10);
    }

    #[test]
    fn marked_stream_notation() {
        let c = counter(Family::V3).unwrap();
        assert_eq!(c.marked_stream("hello, world"), "\u{27e8}bow\u{27e9}hello\u{27e8}eow\u{27e9},\u{27e8}eow\u{27e9}\u{27e8}bow\u{27e9}world\u{27e8}eow\u{27e9}");
        assert_eq!(c.normalize("\u{2018}x\u{2019}"), "'x'");
    }

    #[test]
    fn vocabulary_pins_hold() {
        assert_eq!(hex(&Sha256::digest(PIECES_V3)), PIECES_V3_SHA256);
        assert_eq!(hex(&Sha256::digest(PIECES_V4_7)), PIECES_V4_7_SHA256);
    }
}

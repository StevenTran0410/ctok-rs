//! The minimum-cost tiling, the trailing-newline frame tail and the per-text count.
use crate::types::*;
use std::cell::RefCell;

// Cap retained TLS scratch at 64K elements (~0.75 MiB/thread across CHARS + DP_BUFS) so huge texts release memory.
const SCRATCH_CAP: usize = 1 << 16;

fn trim_vec<T>(v: &mut Vec<T>) {
    v.clear();
    if v.capacity() > SCRATCH_CAP {
        *v = Vec::new();
    }
}

thread_local! {
    static DP_BUFS: RefCell<(Vec<u32>, Vec<u32>)> = const { RefCell::new((Vec::new(), Vec::new())) };
    static CHARS: RefCell<Vec<char>> = const { RefCell::new(Vec::new()) };
}

fn is_ascii_digit_run(s: &[char]) -> bool {
    !s.is_empty() && s.iter().all(|c| c.is_ascii_digit())
}

const INF: u32 = u32::MAX / 2;

/// The right-to-left DP over `text`. `best` starts as INF with `best[n] = 0` and `following` as 0, each `n + 1` long.
fn dp_core(
    text: &[char],
    model: &Model,
    unit: &dyn Fn(char) -> u32,
    best: &mut [u32],
    following: &mut [u32],
) -> (u32, usize) {
    let n = text.len();
    let trie = &model.trie;

    let digit_tie = |best: &[u32], following: &[u32], start: usize, cand: u32| -> bool {
        if cand != best[start] {
            return false;
        }
        let end = following[start] as usize;
        end > start && is_ascii_digit_run(&text[start..end])
    };

    for end in (1..=n).rev() {
        let start = end - 1;
        let packed = trie.get(0, text[start]);
        let step_cost = if (packed & 1) != 0 { 1 } else { unit(text[start]) };
        let cand = best[end] + step_cost;
        if cand < best[start] || digit_tie(best, following, start, cand) {
            best[start] = cand;
            following[start] = end as u32;
        }
        let mut node = packed >> 1;
        if node == 0 {
            continue;
        }
        let mut s = start;
        while s > 0 {
            s -= 1;
            let packed = trie.get(node, text[s]);
            node = packed >> 1;
            if node == 0 {
                break;
            }
            if (packed & 1) != 0 {
                let cand = best[end] + 1;
                // Endpoints decrease: prefer the longer tile except within an ASCII digit run.
                if cand < best[s] || digit_tie(best, following, s, cand) {
                    best[s] = cand;
                    following[s] = end as u32;
                }
            }
        }
    }

    let mut spans = 0usize;
    let mut start = 0usize;
    while start < n {
        start = following[start] as usize;
        spans += 1;
    }
    (best[0], spans)
}

fn dp_tile(text: &[char], model: &Model, unit: &dyn Fn(char) -> u32) -> (u32, usize) {
    let n = text.len();
    if n == 0 {
        return (0, 0);
    }
    assert!(n <= u32::MAX as usize, "text too long for u32 DP indices");
    struct DpGuard<'a>(&'a mut (Vec<u32>, Vec<u32>));
    impl Drop for DpGuard<'_> {
        fn drop(&mut self) {
            trim_vec(&mut self.0 .0);
            trim_vec(&mut self.0 .1);
        }
    }
    DP_BUFS.with(|bufs| {
        let mut bufs = bufs.borrow_mut();
        let guard = DpGuard(&mut bufs);
        let (ref mut best, ref mut following) = *guard.0;
        best.clear();
        best.resize(n + 1, INF);
        best[n] = 0;
        // Storing u32 indices cuts DP following-array memory in half on 64-bit targets.
        following.clear();
        following.resize(n + 1, 0);
        dp_core(text, model, unit, best, following)
    })
}

// A stream is cut wherever no piece can span two neighbouring characters (`Trie::pair_spans`); the
// minimum cost of the whole is then the sum over the segments. Segments are short and repeat a lot, so
// the cost of each segment of up to SEG_MAX characters is kept in a small direct-mapped per-thread cache.
const SEG_MAX: usize = 12;
const CACHE_BITS: u32 = 12;

#[derive(Clone, Copy, Default)]
struct SegEntry {
    key: [u64; 4], // the characters, 21 bits each
    model: u32,    // `Model::id`; 0 marks an empty slot
    cost: u16,
    len: u8,
}

thread_local! {
    static SEG_CACHE: RefCell<Vec<SegEntry>> = const { RefCell::new(Vec::new()) };
}

#[inline]
fn pack_segment(seg: &[char]) -> [u64; 4] {
    let mut key = [0u64; 4];
    for (i, &c) in seg.iter().enumerate() {
        key[i / 3] |= (c as u64) << (21 * (i % 3));
    }
    key
}

#[inline]
fn segment_slot(key: &[u64; 4], len: usize, model: u32) -> usize {
    let mut h = ((len as u64) << 32 | model as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15);
    for &word in key {
        h = (h.rotate_left(5) ^ word).wrapping_mul(0x517C_C1B7_2722_0A95);
    }
    (h >> (64 - CACHE_BITS)) as usize
}

fn segment_cost(seg: &[char], model: &Model, cache: &mut [SegEntry]) -> u32 {
    let unit = |c: char| char_cost(model, c);
    if seg.len() > SEG_MAX {
        return dp_tile(seg, model, &unit).0;
    }
    let key = pack_segment(seg);
    let slot = segment_slot(&key, seg.len(), model.id);
    let hit = &cache[slot];
    if hit.model == model.id && hit.len as usize == seg.len() && hit.key == key {
        return hit.cost as u32;
    }
    let mut best = [INF; SEG_MAX + 1];
    best[seg.len()] = 0;
    let mut following = [0u32; SEG_MAX + 1];
    let cost = dp_core(seg, model, &unit, &mut best, &mut following).0;
    if let Ok(cost16) = u16::try_from(cost) {
        cache[slot] = SegEntry {
            key,
            model: model.id,
            cost: cost16,
            len: seg.len() as u8,
        };
    }
    cost
}

/// The minimum tile cost of a stream; equals `min_vocab_tile(text, model, char_cost)`.
fn stream_cost(text: &[char], model: &Model) -> u32 {
    SEG_CACHE.with(|cell| {
        let mut cache = cell.borrow_mut();
        if cache.is_empty() {
            cache.resize(1 << CACHE_BITS, SegEntry::default());
        }
        let mut total = 0u32;
        let mut start = 0usize;
        for i in 0..text.len() {
            if i + 1 == text.len() || !model.trie.pair_spans(text[i], text[i + 1]) {
                total += segment_cost(&text[start..=i], model, &mut cache);
                start = i + 1;
            }
        }
        total
    })
}

/// The minimum tile count of `text` over the model's trie plus `unit(c)` for a character that is no piece;
/// the reference that `stream_cost` must equal.
#[cfg(test)]
pub fn min_vocab_tile(text: &[char], model: &Model, unit: &dyn Fn(char) -> u32) -> u32 {
    dp_tile(text, model, unit).0
}

/// Frame tail: len(spans) - 1 of the tiling of "\n" * (n + 2) with unit cost 1; 0 for n == 0. Cached in `model.tails`.
pub fn frame_tail(model: &Model, n: usize) -> usize {
    if n == 0 {
        return 0;
    }
    if let Some(&cached) = model.tails.lock().unwrap().get(&n) {
        return cached;
    }
    let run = vec!['\n'; n + 2];
    let (_cost, spans) = dp_tile(&run, model, &|_| 1);
    let tail = spans - 1;
    model.tails.lock().unwrap().insert(n, tail);
    tail
}

/// The count of a PREPARED text without the message overhead: tile cost + frame tail.
/// `None` when a character has no facts in `source`.
pub fn count_text<F: FactSource + ?Sized>(model: &Model, source: &F, norm: &str, raw_head_space: bool) -> Option<u32> {
    struct CharsGuard<'a>(&'a mut Vec<char>);
    impl Drop for CharsGuard<'_> {
        fn drop(&mut self) {
            trim_vec(self.0);
        }
    }
    let (n_tail, s) = CHARS.with(|chars| {
        let mut chars = chars.borrow_mut();
        let guard = CharsGuard(&mut chars);
        guard.0.clear();
        // Reserve exact length for small or ASCII texts; avoid 3-4x over-allocation on huge multi-byte UTF-8.
        if norm.len() <= SCRATCH_CAP || norm.is_ascii() {
            guard.0.reserve(norm.len());
        }
        guard.0.extend(norm.chars());
        let n_tail = guard.0.iter().rev().take_while(|&&c| c == '\n').count();
        let s = crate::stream::stream_norm(&model.meta, source, guard.0, raw_head_space)?;
        Some((n_tail, s))
    })?;
    let tail = frame_tail(model, n_tail) as u32;
    if s.is_empty() {
        return Some(tail);
    }
    let total = stream_cost(&s, model);
    Some(total + tail)
}

#[cfg(test)]
mod tests {
    use super::*;
    use rustc_hash::{FxHashMap, FxHashSet};
    use serde::Deserialize;
    use std::time::Instant;

    fn dummy_meta() -> Meta {
        Meta {
            message_overhead: 7,
            fold_quotes: true,
            allcaps_min: Some(4),
            frame_bow: true,
            turn_markers: true,
        }
    }

    fn model_from_pieces(pieces: &[&str]) -> Model {
        let mut trie = Trie::new();
        for p in pieces {
            trie.insert_piece(p);
        }
        Model::new("test", dummy_meta(), trie, CharSet::new(), FxHashSet::default())
    }

    #[derive(Deserialize)]
    #[serde(tag = "kind")]
    enum GoldenRow {
        #[serde(rename = "vocab")]
        Vocab {
            id: usize,
            pieces: Vec<String>,
            units: FxHashMap<String, u32>,
        },
        #[serde(rename = "dp")]
        Dp { v: usize, t: String, c: u32, s: usize },
        #[serde(rename = "tail")]
        Tail { fam: String, n: usize, len: usize },
    }

    const GOLDEN: &str = include_str!("../tests/data/ctok_tile_golden.jsonl");

    #[test]
    fn cut_cost_equals_whole_dp() {
        // Two models that cut the same streams differently: cached segments must never cross over.
        let m1 = model_from_pieces(&["ab", "abc", "bc", "12", "123", "\u{fdd0}a", "c\u{fdd1}", "\u{e9}1"]);
        let m2 = model_from_pieces(&["a", "b", "ca", "bb", "11", "22", "\u{e9}", "\u{fdd1}\u{fdd0}"]);
        let alphabet: Vec<char> = vec!['a', 'b', 'c', '1', '2', '3', '\n', '\u{e9}', BOW, EOW];
        let mut state: u64 = 0x1234_5678_9abc_def1;
        for round in 0..4000 {
            let len = (round % 40) + 1;
            let text: Vec<char> = (0..len)
                .map(|_| {
                    state = state
                        .wrapping_mul(6364136223846793005)
                        .wrapping_add(1442695040888963407);
                    alphabet[((state >> 33) as usize) % alphabet.len()]
                })
                .collect();
            for m in [&m1, &m2] {
                let unit = |c: char| char_cost(m, c);
                assert_eq!(stream_cost(&text, m), min_vocab_tile(&text, m, &unit), "{text:?}");
            }
        }
        // A run longer than SEG_MAX with no cut inside it goes through the whole-text DP.
        let long: Vec<char> = "ab".repeat(20).chars().collect();
        let unit = |c: char| char_cost(&m1, c);
        assert_eq!(stream_cost(&long, &m1), min_vocab_tile(&long, &m1, &unit));
    }
    #[test]
    fn cut_cost_equals_whole_dp_on_golden_streams() {
        let raw = include_str!("../tests/data/ctok_stream_golden.jsonl");
        let mut checked = 0usize;
        for line in raw.lines().filter(|l| !l.is_empty()) {
            let row: serde_json::Value = serde_json::from_str(line).unwrap();
            let (Some(family), Some(stream)) = (row["family"].as_str(), row["stream"].as_str()) else {
                continue;
            };
            let counter = match family {
                "v3" => crate::counter(crate::Family::V3),
                "v4.7" => crate::counter(crate::Family::V4_7),
                _ => crate::counter(crate::Family::V4_8),
            }
            .unwrap();
            let model = counter.model();
            let chars: Vec<char> = stream.chars().collect();
            let unit = |c: char| char_cost(model, c);
            assert_eq!(
                stream_cost(&chars, model),
                min_vocab_tile(&chars, model, &unit),
                "{family} {stream:?}"
            );
            checked += 1;
        }
        assert!(checked > 1000, "only {checked} golden streams checked");
    }
    #[test]
    fn dp_basic_and_digit_tie() {
        let m = model_from_pieces(&["1", "2", "3", "4", "12", "23", "34", "123", "234"]);
        let text: Vec<char> = "1234".chars().collect();
        let (cost, spans) = dp_tile(&text, &m, &|_| 1);
        assert_eq!((cost, spans), (2, 2));

        // A non-ASCII digit inside the run must not trigger the digit tie.
        let m2 = model_from_pieces(&["12\u{0662}", "12", "\u{0662}", "\u{0662}34", "34", "3", "4"]);
        let t2: Vec<char> = "12\u{0662}34".chars().collect();
        assert_eq!(dp_tile(&t2, &m2, &|_| 1), (2, 2));

        assert_eq!(dp_tile(&[], &m, &|_| 1), (0, 0));
        assert_eq!(min_vocab_tile(&[], &m, &|_| 1), 0);
        assert_eq!(frame_tail(&m, 0), 0);
    }

    #[test]
    fn frame_tail_ladder_and_char_cost_floor() {
        let mut trie = Trie::new();
        for p in ["\n", "\n\n", "\n\n\n\n"] {
            trie.insert_piece(p);
        }
        let mut unit_pieces = CharSet::new();
        unit_pieces.insert('a');
        let mut byte_tokens = FxHashSet::default();
        byte_tokens.insert(byte_token_key(&[0xF0, 0x9F])); // 2-byte prefix of the 4-byte U+1F600

        let m = Model::new("test", dummy_meta(), trie, unit_pieces, byte_tokens);
        assert_eq!(frame_tail(&m, 0), 0);
        assert_eq!(frame_tail(&m, 1), 1);
        assert_eq!(frame_tail(&m, 2), 0);
        assert_eq!(frame_tail(&m, 3), 1);
        assert_eq!(frame_tail(&m, 4), 1);
        assert_eq!(m.tails.lock().unwrap().get(&2), Some(&0));

        // Markers cost 1; an escaped literal falls to the byte floor (3 bytes); 'a' is a unit piece;
        // U+1F600 (4 bytes, 2-byte prefix) costs 1 + 2.
        let s: Vec<char> = vec![BOW, '\u{e000}', 'a', '\u{1f600}'];
        assert_eq!(min_vocab_tile(&s, &m, &|c| char_cost(&m, c)), 1 + 3 + 1 + 3);
    }

    #[test]
    fn golden_dp_matches_reference() {
        let mut vocabs: FxHashMap<usize, (Model, FxHashMap<char, u32>)> = FxHashMap::default();
        let mut dp_rows = 0usize;
        for line in GOLDEN.lines().filter(|l| !l.is_empty()) {
            match serde_json::from_str::<GoldenRow>(line).expect("parse golden row") {
                GoldenRow::Vocab { id, pieces, units } => {
                    let mut trie = Trie::new();
                    for p in &pieces {
                        trie.insert_piece(p);
                    }
                    let mut unit_map = FxHashMap::default();
                    for (k, v) in units {
                        let mut cs = k.chars();
                        let ch = cs.next().expect("non-empty unit key");
                        assert!(cs.next().is_none());
                        unit_map.insert(ch, v);
                    }
                    let model = Model::new("golden", dummy_meta(), trie, CharSet::new(), FxHashSet::default());
                    vocabs.insert(id, (model, unit_map));
                }
                GoldenRow::Dp { v, t, c, s } => {
                    let (model, units) = vocabs.get(&v).expect("vocab must precede dp row");
                    let chars: Vec<char> = t.chars().collect();
                    let unit_fn = |ch: char| -> u32 { units[&ch] };
                    let (got_cost, got_spans) = dp_tile(&chars, model, &unit_fn);
                    assert_eq!(got_cost, c, "cost mismatch for vocab={v} text={t:?}");
                    assert_eq!(got_spans, s, "span count mismatch for vocab={v} text={t:?}");
                    dp_rows += 1;
                }
                GoldenRow::Tail { .. } => {}
            }
        }
        assert!(dp_rows >= 3000, "expected >= 3000 golden dp rows, got {dp_rows}");
    }

    #[test]
    fn golden_frame_tail_real_models() {
        let v3 = crate::counter(crate::Family::V3).expect("v3");
        let v47 = crate::counter(crate::Family::V4_7).expect("v4.7");
        let mut tail_rows = 0usize;
        for line in GOLDEN.lines().filter(|l| !l.is_empty()) {
            if let GoldenRow::Tail { fam, n, len } = serde_json::from_str::<GoldenRow>(line).expect("parse golden row")
            {
                let model = match fam.as_str() {
                    "v3" => v3.model(),
                    "v4.7" => v47.model(),
                    other => panic!("unexpected family {other}"),
                };
                assert_eq!(frame_tail(model, n), len, "frame_tail mismatch for {fam} n={n}");
                assert_eq!(frame_tail(model, n), len);
                tail_rows += 1;
            }
        }
        assert!(tail_rows > 0);
    }

    #[test]
    fn count_text_smoke() {
        let m = model_from_pieces(&["\n", "\n\n", "\u{fdd0}ab\u{fdd1}", "ab", "a", "b"]);
        let mut facts: FxHashMap<char, CharFacts> = FxHashMap::default();
        for ch in ['a', 'b'] {
            facts.insert(
                ch,
                CharFacts {
                    cls: WORDY,
                    hk: HK_LETTER,
                    flags: F_LOWER | F_LM,
                    low: [ch, '\0', '\0'],
                    low_n: 1,
                },
            );
        }
        facts.insert(
            '\n',
            CharFacts {
                cls: SPACE,
                hk: HK_PUNCT,
                flags: 0,
                low: ['\n', '\0', '\0'],
                low_n: 1,
            },
        );
        assert_eq!(count_text(&m, &facts, "ab\n", false), Some(2));
        assert_eq!(count_text(&m, &facts, "", false), Some(1));
        assert_eq!(count_text(&m, &facts, "abc", false), None);

        let mut m_nobow = Model::new(
            "nobow",
            Meta {
                frame_bow: false,
                ..dummy_meta()
            },
            Trie::new(),
            CharSet::new(),
            FxHashSet::default(),
        );
        m_nobow.trie.insert_piece("\n");
        m_nobow.trie.insert_piece("\n\n");
        assert_eq!(count_text(&m_nobow, &facts, "", false), Some(0));
        assert_eq!(count_text(&m_nobow, &facts, "\n", false), Some(1));
    }

    #[test]
    fn stress_two_million_chars() {
        let mut trie = Trie::new();
        let alphabet: Vec<char> = "0123456789abcdefghijklmnopqrstuvwxyz".chars().collect();
        for &c in &alphabet {
            trie.insert_piece(&c.to_string());
        }
        for p in [
            "01", "12", "23", "34", "45", "56", "67", "78", "89", "012", "123", "234", "345", "456", "567", "678",
            "789", "abc", "def", "the", "and", "ing", "tion", "0123",
        ] {
            trie.insert_piece(p);
        }
        let mut unit_pieces = CharSet::new();
        for &c in &alphabet {
            unit_pieces.insert(c);
        }
        let model = Model::new("stress", dummy_meta(), trie, unit_pieces, FxHashSet::default());

        let n = 2_000_000usize;
        let mut text = Vec::with_capacity(n);
        let mut state: u64 = 0x9e37_79b9_7f4a_7c15;
        for _ in 0..n {
            state = state
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            text.push(alphabet[((state >> 32) as usize) % alphabet.len()]);
        }
        let t0 = Instant::now();
        let cost = min_vocab_tile(&text, &model, &|c| char_cost(&model, c));
        let elapsed = t0.elapsed();
        println!(
            "stress_two_million_chars: n={n} cost={cost} elapsed={:.3}s",
            elapsed.as_secs_f64()
        );
        assert!(cost > 0 && cost <= n as u32);
        #[cfg(not(debug_assertions))]
        assert!(
            elapsed.as_secs_f64() < 3.0,
            "release-mode 2M-char stress took {:.3}s",
            elapsed.as_secs_f64()
        );
    }

    #[test]
    fn tls_scratch_retention_cap() {
        let m = model_from_pieces(&["ab", "a", "b", "\n"]);
        let tables = crate::unicode::tables();
        let small = "ab ".repeat(100);
        assert!(count_text(&m, tables, &small, false).is_some());
        CHARS.with(|c| {
            let cap = c.borrow().capacity();
            assert!(cap >= small.len() && cap <= SCRATCH_CAP);
        });
        let chars100: Vec<char> = small.chars().collect();
        dp_tile(&chars100, &m, &|_| 1);
        DP_BUFS.with(|b| {
            let b = b.borrow();
            assert!(b.0.capacity() > 0 && b.0.capacity() <= SCRATCH_CAP);
            assert!(b.1.capacity() > 0 && b.1.capacity() <= SCRATCH_CAP);
        });

        let huge = "ab".repeat(SCRATCH_CAP);
        assert!(count_text(&m, tables, &huge, false).is_some());
        CHARS.with(|c| assert_eq!(c.borrow().capacity(), 0));
        let chars_huge: Vec<char> = huge.chars().collect();
        dp_tile(&chars_huge, &m, &|_| 1);
        DP_BUFS.with(|b| {
            let b = b.borrow();
            assert_eq!(b.0.capacity(), 0);
            assert_eq!(b.1.capacity(), 0);
        });
    }
}

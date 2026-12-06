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

fn dp_tile(text: &[char], model: &Model, unit: &dyn Fn(char) -> u32) -> (u32, usize) {
    let n = text.len();
    if n == 0 {
        return (0, 0);
    }
    assert!(n <= u32::MAX as usize, "text too long for u32 DP indices");
    const INF: u32 = u32::MAX / 2;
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
            let node = trie.get(0, text[start]);
            let step_cost = if node.is_some_and(|x| trie.is_term(x)) {
                1
            } else {
                unit(text[start])
            };
            let cand = best[end] + step_cost;
            if cand < best[start] || digit_tie(best, following, start, cand) {
                best[start] = cand;
                following[start] = end as u32;
            }
            let Some(mut node) = node else {
                continue;
            };
            let mut s = start;
            while s > 0 {
                s -= 1;
                match trie.get(node, text[s]) {
                    None => break,
                    Some(nx) => node = nx,
                }
                if trie.is_term(node) {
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
    })
}

/// The minimum tile count of `text` over the model's trie plus `unit(c)` for a character that is no piece.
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
    let total = min_vocab_tile(&s, model, &|c| char_cost(model, c));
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
        DP_BUFS.with(|b| {
            let b = b.borrow();
            assert!(b.0.capacity() > 0 && b.0.capacity() <= SCRATCH_CAP);
            assert!(b.1.capacity() > 0 && b.1.capacity() <= SCRATCH_CAP);
        });

        let huge = "ab".repeat(SCRATCH_CAP);
        assert!(count_text(&m, tables, &huge, false).is_some());
        CHARS.with(|c| assert_eq!(c.borrow().capacity(), 0));
        DP_BUFS.with(|b| {
            let b = b.borrow();
            assert_eq!(b.0.capacity(), 0);
            assert_eq!(b.1.capacity(), 0);
        });
    }
}

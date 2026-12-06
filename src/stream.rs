//! The marked stream: runs, case marking, boundary markers and the seam rewrite.
use crate::types::*;
use std::cell::RefCell;

// Cap retained TLS scratch at 64K elements (~2.75 MiB max per thread) so huge texts do not pin memory.
const SCRATCH_CAP: usize = 1 << 16;

fn trim_vec<T>(v: &mut Vec<T>) {
    v.clear();
    if v.capacity() > SCRATCH_CAP {
        *v = Vec::new();
    }
}

struct StreamBufsGuard<'a>(&'a mut (Vec<Facts>, Vec<Run>, Vec<char>));

thread_local! {
    static STREAM_BUFS: RefCell<(Vec<Facts>, Vec<Run>, Vec<char>)> =
        const { RefCell::new((Vec::new(), Vec::new(), Vec::new())) };
}

impl Drop for StreamBufsGuard<'_> {
    fn drop(&mut self) {
        trim_vec(&mut self.0 .0);
        trim_vec(&mut self.0 .1);
        trim_vec(&mut self.0 .2);
    }
}

#[derive(Clone, Copy)]
struct Run {
    cls: u8,
    start: usize,
    end: usize,
    // TURN runs append a trailing ':' as PUNCT without allocating a per-run buffer.
    colon: bool,
}

fn push_run(fs: &[Facts], runs: &mut Vec<Run>, mut cls: u8, start: usize, end: usize) {
    let mut colon = false;
    if cls == TURN {
        cls = PUNCT;
        colon = true;
    }
    if cls != HARD || end - start == 1 {
        runs.push(Run { cls, start, end, colon });
        return;
    }
    let mut sub_start = start;
    let mut kind = fs[start].hk();
    for (idx, &f) in fs.iter().enumerate().take(end).skip(start + 1) {
        if !(f.sel() || f.hk() == kind) {
            runs.push(Run {
                cls: HARD,
                start: sub_start,
                end: idx,
                colon: false,
            });
            sub_start = idx;
            kind = f.hk();
        }
    }
    runs.push(Run {
        cls: HARD,
        start: sub_start,
        end,
        colon: false,
    });
}

fn split_runs(fs: &[Facts], runs: &mut Vec<Run>) {
    runs.clear();
    if fs.is_empty() {
        return;
    }
    let f0 = fs[0];
    let mut cur_cls = if f0.cls() == WORDY && f0.stray() {
        STRAY
    } else {
        f0.cls()
    };
    let mut cur_start = 0usize;
    for (idx, &f) in fs.iter().enumerate().skip(1) {
        let c = f.cls();
        // a stray run also takes further stray wordy characters; this test must precede the class test
        if (cur_cls == STRAY && c == WORDY && f.stray()) || c == cur_cls {
            continue;
        } else if c == WORDY && f.stray() && cur_cls != WORDY {
            push_run(fs, runs, cur_cls, cur_start, idx);
            cur_start = idx;
            cur_cls = STRAY;
        } else {
            push_run(fs, runs, cur_cls, cur_start, idx);
            cur_start = idx;
            cur_cls = c;
        }
    }
    push_run(fs, runs, cur_cls, cur_start, fs.len());
}

#[inline]
fn has_border_flag(f: Facts) -> bool {
    f.sel() || f.mlp() || f.dborder()
}

#[inline]
fn hard_bow(fs: &[Facts], r: Run) -> bool {
    has_border_flag(fs[r.start])
}

#[inline]
fn hard_eow(fs: &[Facts], r: Run) -> bool {
    if r.colon {
        return true;
    }
    has_border_flag(fs[r.end - 1])
}

#[inline]
fn opens_word(norm: &[char], runs: &[Run], i: usize) -> bool {
    let r = runs[i];
    !r.colon
        && r.end - r.start == 1
        && norm[r.start] == '\''
        && i + 1 < runs.len()
        && matches!(runs[i + 1].cls, WORDY | STRAY)
}

#[inline]
fn is_contraction_suffix(span: &[char]) -> bool {
    span.len() <= 2
        && CONTRACTION_SUFFIXES
            .iter()
            .any(|s| s.len() == span.len() && s.bytes().zip(span).all(|(b, &c)| b as u32 == c as u32))
}

fn contraction_seam(fs: &[Facts], norm: &[char], runs: &[Run], i: usize) -> bool {
    if i == 0 {
        return false;
    }
    let r = runs[i];
    if r.colon || !is_contraction_suffix(&norm[r.start..r.end]) {
        return false;
    }
    let prev = runs[i - 1];
    if prev.cls != PUNCT || prev.colon || prev.end - prev.start != 1 || norm[prev.start] != '\'' {
        return false;
    }
    i < 2 || !(runs[i - 2].cls == PUNCT || hard_eow(fs, runs[i - 2]))
}

#[inline]
fn borders_space(meta: &Meta, norm: &[char], runs: &[Run], i: usize, right: bool) -> bool {
    if !right {
        if i == 0 {
            return meta.frame_bow;
        }
        let r = runs[i - 1];
        return r.cls == SPACE && norm[r.end - 1] == ' ';
    }
    if i + 1 >= runs.len() {
        return false;
    }
    let r = runs[i + 1];
    r.cls == SPACE && norm[r.start] == ' ' && (r.end - r.start == 1 || norm[r.start + 1] != ' ')
}

#[inline]
fn lowercase_of<F: FactSource + ?Sized>(source: &F, f: Facts, c: char) -> ([char; 3], u8) {
    if f.lowself() {
        ([c, '\0', '\0'], 1)
    } else {
        source.lowercase(c)
    }
}

#[inline]
fn low_is_self<F: FactSource + ?Sized>(source: &F, f: Facts, c: char) -> bool {
    if f.lowself() {
        return true;
    }
    let (low, n) = source.lowercase(c);
    n == 1 && low[0] == c
}

#[inline]
fn push_low<F: FactSource + ?Sized>(source: &F, f: Facts, c: char, out: &mut Vec<char>) {
    if f.lowself() {
        out.push(c);
        return;
    }
    let (low, n) = source.lowercase(c);
    out.extend_from_slice(&low[..n as usize]);
}

/// `span` and `fs` cover the same characters.
fn mark_case<F: FactSource + ?Sized>(
    source: &F,
    fs: &[Facts],
    span: &[char],
    allcaps_min: Option<usize>,
    head_mark: bool,
    out: &mut Vec<char>,
) {
    out.clear();
    if head_mark {
        out.extend_from_slice(span);
        return;
    }
    if span.iter().any(|&c| c == '\u{0130}' || c == '\u{1e9e}') {
        let tail = &span[1..];
        let any_tail_upper = tail
            .iter()
            .zip(&fs[1..])
            .any(|(&c, &f)| c != '\u{0130}' && c != '\u{1e9e}' && f.upper());
        if fs[0].upper() && span[0] != '\u{0130}' && span[0] != '\u{1e9e}' && !any_tail_upper {
            out.push(SHIFT);
            push_low(source, fs[0], span[0], out);
            for (&c, &f) in tail.iter().zip(&fs[1..]) {
                if c == '\u{0130}' || c == '\u{1e9e}' {
                    out.push(c);
                } else {
                    push_low(source, f, c, out);
                }
            }
            return;
        }
        out.extend_from_slice(span);
        return;
    }
    let mut has_cased = false;
    let mut all_upper = true;
    for &f in fs {
        if f.upper() {
            has_cased = true;
        } else if f.lower() {
            has_cased = true;
            all_upper = false;
        }
    }
    if let Some(min) = allcaps_min {
        if has_cased && all_upper && span.len() >= min {
            let unlowerable = span
                .iter()
                .zip(fs)
                .any(|(&c, &f)| f.lm() && !f.lower() && (!f.upper() || low_is_self(source, f, c)));
            if !unlowerable {
                out.push(CAPS);
                for (&c, &f) in span.iter().zip(fs) {
                    if f.lowself() {
                        out.push(if c == '\u{03c2}' { '\u{03c3}' } else { c });
                    } else {
                        let (low, n) = source.lowercase(c);
                        for &lc in &low[..n as usize] {
                            out.push(if lc == '\u{03c2}' { '\u{03c3}' } else { lc });
                        }
                    }
                }
                return;
            }
        }
    }
    if fs[0].upper() && !fs[1..].iter().any(|f| f.upper()) {
        let (low0, n0) = lowercase_of(source, fs[0], span[0]);
        if !(n0 == 1 && low0[0] == span[0]) {
            out.push(SHIFT);
            out.extend_from_slice(&low0[..n0 as usize]);
            for (&c, &f) in span[1..].iter().zip(&fs[1..]) {
                push_low(source, f, c, out);
            }
            return;
        }
    }
    out.extend_from_slice(span);
}

/// The marked stream of an already prepared text, as chars. Does its own `rstrip("\n")`.
/// `None` when a character of `norm` has no facts in `source`.
pub fn stream_norm<F: FactSource + ?Sized>(
    meta: &Meta,
    source: &F,
    norm: &[char],
    raw_head_space: bool,
) -> Option<Vec<char>> {
    let mut end = norm.len();
    while end > 0 && norm[end - 1] == '\n' {
        end -= 1;
    }
    let mut norm = &norm[..end];
    if meta.frame_bow && raw_head_space && norm.first() == Some(&' ') && norm.get(1) != Some(&' ') {
        norm = &norm[1..];
    }
    STREAM_BUFS.with(|bufs| {
        let mut bufs = bufs.borrow_mut();
        let guard = StreamBufsGuard(&mut bufs);
        let (ref mut fs, ref mut runs, ref mut case_buf) = *guard.0;
        fs.clear();
        fs.reserve(norm.len());
        for &c in norm {
            fs.push(Facts(source.word(c)?));
        }
        let fs = &fs[..];
        split_runs(fs, runs);
        if runs.is_empty() {
            return Some(if meta.frame_bow { vec![BOW] } else { Vec::new() });
        }
        let first = runs[0];
        let head_quote = opens_word(norm, runs, 0);
        let has_own_bow = !head_quote
            && (matches!(first.cls, WORDY | PUNCT | STRAY)
                || hard_bow(fs, first)
                || (first.cls == SPACE && norm[first.start] == ' '));

        let mut out = Vec::with_capacity(norm.len() + norm.len() / 2 + 2);
        if !has_own_bow && meta.frame_bow {
            out.push(if head_quote { ' ' } else { BOW });
        }

        let n_runs = runs.len();
        for (i, &r) in runs.iter().enumerate() {
            let body = &norm[r.start..r.end];
            if r.cls == WORDY {
                let fused = i > 0 && runs[i - 1].cls == STRAY;
                mark_case(source, &fs[r.start..r.end], body, meta.allcaps_min, fused, case_buf);
                let mut k = 0usize;
                while k < case_buf.len() && (case_buf[k] == SHIFT || case_buf[k] == CAPS) {
                    out.push(case_buf[k]);
                    k += 1;
                }
                if !(fused || contraction_seam(fs, norm, runs, i)) {
                    out.push(BOW);
                }
                out.extend_from_slice(&case_buf[k..]);
                out.push(EOW);
            } else if r.cls == STRAY {
                let letter_follows = i + 1 < n_runs && runs[i + 1].cls == WORDY;
                out.push(BOW);
                out.extend_from_slice(body);
                if !letter_follows {
                    out.push(EOW);
                }
            } else if r.cls == PUNCT || hard_bow(fs, r) || hard_eow(fs, r) {
                let takes_bow = borders_space(meta, norm, runs, i, false)
                    && !opens_word(norm, runs, i)
                    && (r.cls == PUNCT || hard_bow(fs, r));
                let takes_eow = borders_space(meta, norm, runs, i, true) && (r.cls == PUNCT || hard_eow(fs, r));
                if takes_bow {
                    out.push(BOW);
                }
                out.extend_from_slice(body);
                if r.colon {
                    out.push(':');
                }
                if takes_eow {
                    out.push(EOW);
                }
            } else {
                out.extend_from_slice(body);
                if r.colon {
                    out.push(':');
                }
            }
        }

        // Seam rewrite: `(.)EOW" "([SHIFT|CAPS]*)BOW` -> `\1 EOW \2 BOW` (`.` excludes `\n`, left to right, non-overlapping).
        let n = out.len();
        let mut read = 0usize;
        let mut write = 0usize;
        while read < n {
            if read + 3 < n && out[read] != '\n' && out[read + 1] == EOW && out[read + 2] == ' ' {
                let mut k = read + 3;
                while k < n && (out[k] == SHIFT || out[k] == CAPS) {
                    k += 1;
                }
                if k < n && out[k] == BOW {
                    out[write] = out[read];
                    out[write + 1] = EOW;
                    write += 2;
                    for idx in (read + 3)..=k {
                        out[write] = out[idx];
                        write += 1;
                    }
                    read = k + 1;
                    continue;
                }
            }
            out[write] = out[read];
            write += 1;
            read += 1;
        }
        out.truncate(write);
        Some(out)
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use rustc_hash::FxHashMap;
    use serde::Deserialize;
    use std::collections::HashMap;

    type Facts = FxHashMap<char, CharFacts>;

    #[derive(Deserialize)]
    struct FactsHeader {
        facts: HashMap<String, (u8, u8, u8, String)>,
    }

    #[derive(Deserialize)]
    struct GoldenRow {
        family: String,
        norm: String,
        head_space: bool,
        stream: String,
    }

    pub(crate) fn meta_for(family: &str) -> Meta {
        match family {
            "v3" => Meta {
                message_overhead: 7,
                fold_quotes: true,
                allcaps_min: Some(4),
                frame_bow: true,
                turn_markers: true,
            },
            "v4.7" => Meta {
                message_overhead: 11,
                fold_quotes: false,
                allcaps_min: None,
                frame_bow: true,
                turn_markers: true,
            },
            "v4.8" => Meta {
                message_overhead: 6,
                fold_quotes: false,
                allcaps_min: None,
                frame_bow: false,
                turn_markers: false,
            },
            _ => panic!("unknown family: {family}"),
        }
    }

    fn golden_facts() -> Facts {
        let raw = include_str!("../tests/data/ctok_stream_golden.jsonl");
        let first_line = raw.lines().next().expect("missing header line");
        let header: FactsHeader = serde_json::from_str(first_line).expect("invalid header json");
        let mut facts = Facts::default();
        for (k, (cls, hk, flags, low_s)) in header.facts {
            let mut k_chars = k.chars();
            let c = k_chars.next().unwrap();
            assert!(k_chars.next().is_none());
            let low_vec: Vec<char> = low_s.chars().collect();
            assert!(low_vec.len() <= 3);
            let mut low = ['\0'; 3];
            low[..low_vec.len()].copy_from_slice(&low_vec);
            facts.insert(
                c,
                CharFacts {
                    cls,
                    hk,
                    flags,
                    low,
                    low_n: low_vec.len() as u8,
                },
            );
        }
        facts
    }

    fn run_stream<F: FactSource>(meta: &Meta, facts: &F, norm: &str, head_space: bool) -> String {
        let chars: Vec<char> = norm.chars().collect();
        stream_norm(meta, facts, &chars, head_space)
            .expect("missing facts")
            .into_iter()
            .collect()
    }

    #[test]
    fn golden_stream_matches_reference() {
        let raw = include_str!("../tests/data/ctok_stream_golden.jsonl");
        let facts = golden_facts();
        let table = crate::unicode::tables();
        let metas = [
            ("v3", meta_for("v3")),
            ("v4.7", meta_for("v4.7")),
            ("v4.8", meta_for("v4.8")),
        ];
        let mut count = 0usize;
        for line in raw.lines().skip(1) {
            let row: GoldenRow = serde_json::from_str(line).expect("invalid golden row");
            let meta = &metas.iter().find(|(f, _)| *f == row.family).unwrap().1;
            let got = run_stream(meta, &facts, &row.norm, row.head_space);
            assert_eq!(
                got, row.stream,
                "mismatch (golden facts) family={} norm={:?}",
                row.family, row.norm
            );
            // the embedded tables must give the same stream as the facts recorded with the golden data
            let got = run_stream(meta, table, &row.norm, row.head_space);
            assert_eq!(
                got, row.stream,
                "mismatch (embedded tables) family={} norm={:?}",
                row.family, row.norm
            );
            count += 1;
        }
        assert!(count >= 3000, "expected >= 3000 golden rows, got {count}");
    }

    #[test]
    fn embedded_tables_match_golden_facts() {
        let facts = golden_facts();
        let table = crate::unicode::tables();
        for (&c, g) in &facts {
            let t = table.facts(c).unwrap();
            assert_eq!(
                (t.cls, t.hk, t.flags, t.low()),
                (g.cls, g.hk, g.flags, g.low()),
                "facts of U+{:04X}",
                c as u32
            );
        }
    }

    #[test]
    fn edge_empty_and_newlines() {
        let facts = golden_facts();
        let v3 = meta_for("v3");
        let v48 = meta_for("v4.8");
        assert_eq!(run_stream(&v3, &facts, "", false), format!("{BOW}"));
        assert_eq!(run_stream(&v48, &facts, "", false), "");
        assert_eq!(run_stream(&v3, &facts, "\n\n", false), format!("{BOW}"));
        assert_eq!(run_stream(&v48, &facts, "\n\n", false), "");
    }

    #[test]
    fn edge_leading_single_space() {
        let facts = golden_facts();
        let v3 = meta_for("v3");
        let v48 = meta_for("v4.8");
        assert_eq!(run_stream(&v3, &facts, " a", true), format!("{BOW}a{EOW}"));
        assert_eq!(run_stream(&v3, &facts, " a", false), format!(" {BOW}a{EOW}"));
        assert_eq!(run_stream(&v3, &facts, "  a", true), format!("  {BOW}a{EOW}"));
        assert_eq!(run_stream(&v48, &facts, " a", true), format!(" {BOW}a{EOW}"));
    }

    #[test]
    fn edge_contraction_seam() {
        let facts = golden_facts();
        let v3 = meta_for("v3");
        assert_eq!(run_stream(&v3, &facts, "it's", false), format!("{BOW}it{EOW}'s{EOW}"));
        assert_eq!(
            run_stream(&v3, &facts, "x'S", false),
            format!("{BOW}x{EOW}'{SHIFT}{BOW}s{EOW}")
        );
        assert_eq!(run_stream(&v3, &facts, "!'s", false), format!("{BOW}!'{BOW}s{EOW}"));
    }

    #[test]
    fn edge_turkish_i_branch() {
        let facts = golden_facts();
        let v3 = meta_for("v3");
        assert_eq!(
            run_stream(&v3, &facts, "A\u{0130}b", false),
            format!("{SHIFT}{BOW}a\u{0130}b{EOW}")
        );
        assert_eq!(
            run_stream(&v3, &facts, "A\u{0130}B", false),
            format!("{BOW}A\u{0130}B{EOW}")
        );
        assert_eq!(
            run_stream(&v3, &facts, "\u{0130}a", false),
            format!("{BOW}\u{0130}a{EOW}")
        );
    }

    #[test]
    fn edge_stray_mark_at_start() {
        let facts = golden_facts();
        let v3 = meta_for("v3");
        assert_eq!(run_stream(&v3, &facts, "\u{0301}", false), format!("{BOW}\u{0301}"));
        assert_eq!(
            run_stream(&v3, &facts, "\u{0345}", false),
            format!("{BOW}\u{0345}{EOW}")
        );
        assert_eq!(
            run_stream(&v3, &facts, "\u{0345}Abc", false),
            format!("{BOW}\u{0345}Abc{EOW}")
        );
    }

    #[test]
    fn missing_facts_returns_none() {
        let facts = golden_facts();
        let v3 = meta_for("v3");
        assert_eq!(stream_norm(&v3, &facts, &['\u{2603}'], false), None);
        let mut partial = facts.clone();
        partial.remove(&'\n');
        // a trailing newline is stripped before facts are needed
        assert!(stream_norm(&v3, &partial, &['a', '\n'], false).is_some());
    }

    #[test]
    fn tls_stream_scratch_retention_cap() {
        let tables = crate::unicode::tables();
        let v3 = meta_for("v3");
        let small: Vec<char> = "hello world ".repeat(10).chars().collect();
        assert!(stream_norm(&v3, tables, &small, false).is_some());
        STREAM_BUFS.with(|bufs| {
            let b = bufs.borrow();
            assert!(b.0.capacity() >= small.len() && b.0.capacity() <= SCRATCH_CAP);
            assert!(b.1.capacity() > 0 && b.1.capacity() <= SCRATCH_CAP);
            assert!(b.2.capacity() > 0 && b.2.capacity() <= SCRATCH_CAP);
        });

        let huge: Vec<char> = "a ".repeat(SCRATCH_CAP).chars().collect();
        assert!(huge.len() > SCRATCH_CAP);
        assert!(stream_norm(&v3, tables, &huge, false).is_some());
        STREAM_BUFS.with(|bufs| {
            let b = bufs.borrow();
            assert_eq!(b.0.capacity(), 0);
            assert_eq!(b.1.capacity(), 0);
            assert!(b.2.capacity() <= SCRATCH_CAP);
        });
    }
}

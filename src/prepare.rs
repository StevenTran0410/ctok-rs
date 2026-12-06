//! Text preparation: reserved-string recognition, NFC and the measured character folds.
use crate::types::*;
use crate::unicode::Tables;
use std::borrow::Cow;

#[inline]
fn starts_with_ci(b: &[u8], pat: &[u8]) -> bool {
    b.len() >= pat.len() && b[..pat.len()].eq_ignore_ascii_case(pat)
}

/// One iteration of `/?antml:` at `pos`; returns the position after it.
fn antml_step(b: &[u8], pos: usize) -> Option<usize> {
    if b.get(pos) == Some(&b'/') && starts_with_ci(&b[pos + 1..], b"antml:") {
        Some(pos + 1 + 6)
    } else if starts_with_ci(&b[pos..], b"antml:") {
        Some(pos + 6)
    } else {
        None
    }
}

/// Removes the reserved namespace prefix (a repeatable ASCII case-insensitive tag name) that directly
/// follows an opening angle bracket, with up to two slashes between them (two slashes keep one). It is only
/// removed when a character other than an angle bracket follows it.
fn strip_namespace(s: &str) -> Cow<'_, str> {
    let b = s.as_bytes();
    if !b.contains(&b'<') {
        return Cow::Borrowed(s);
    }
    let mut out = String::new();
    let mut copied = 0usize; // bytes of `s` already emitted
    let mut cursor = 0usize; // no match may start before this
    while let Some(off) = b[cursor..].iter().position(|&x| x == b'<') {
        let k = cursor + off + 1; // a match starts right after the '<'
        let mut slash = "";
        let mut pos = k;
        if b.get(pos) == Some(&b'/') {
            slash = "/";
            pos += 1;
        }
        let first = antml_step(b, pos);
        let Some(first_end) = first else {
            cursor = k;
            continue;
        };
        let mut ends = vec![first_end];
        while let Some(next) = antml_step(b, *ends.last().unwrap()) {
            ends.push(next);
        }
        // greedy repetition with backtracking against the lookahead `[^<>]`
        let end = ends
            .iter()
            .rev()
            .find(|&&e| e < b.len() && b[e] != b'<' && b[e] != b'>');
        match end {
            Some(&e) => {
                out.push_str(&s[copied..k]);
                out.push_str(slash);
                copied = e;
                cursor = e;
            }
            None => cursor = k,
        }
    }
    if copied == 0 && out.is_empty() {
        return Cow::Borrowed(s);
    }
    out.push_str(&s[copied..]);
    Cow::Owned(out)
}

enum Part<'a> {
    Text(&'a str),
    Turn(char),
}

/// Splits at `Human:` / `Assistant:` that directly follow two newlines (case-insensitive on ASCII).
fn split_turns(s: &str) -> Vec<Part<'_>> {
    let b = s.as_bytes();
    let mut parts = Vec::new();
    let mut last = 0usize;
    let mut pos = 0usize;
    while pos + 7 < b.len() {
        // Jump straight to the next newline instead of testing every byte offset.
        let Some(off) = b[pos..b.len() - 7].iter().position(|&x| x == b'\n') else {
            break;
        };
        let nl = pos + off;
        if b[nl + 1] == b'\n' {
            let i = nl + 2;
            let hit = if starts_with_ci(&b[i..], b"human:") {
                Some((6, HUMAN))
            } else if starts_with_ci(&b[i..], b"assistant:") {
                Some((10, ASSISTANT))
            } else {
                None
            };
            if let Some((len, glyph)) = hit {
                parts.push(Part::Text(&s[last..i]));
                parts.push(Part::Turn(glyph));
                last = i + len;
                pos = last;
                continue;
            }
            pos = nl + 1;
        } else {
            pos = nl + 2;
        }
    }
    parts.push(Part::Text(&s[last..]));
    parts
}

/// Returns `true` iff all 8 bytes in `w` pass `normalize_into` unchanged (ASCII `< 0x80`, not `0x7F`, and `>= 0x20` or `\t`/`\n`).
#[inline]
fn is_clean_ascii_chunk(w: u64) -> bool {
    const LO: u64 = 0x0101_0101_0101_0101;
    const HI: u64 = 0x8080_8080_8080_8080;
    if (w & HI) != 0 {
        return false;
    }
    // High bit is 0 in every lane, so bit 7 acts as a borrow/carry guard across bytes.
    let eq7f = w.wrapping_add(LO) & HI;
    let lt20 = !((w | HI).wrapping_sub(0x20 * LO)) & HI;
    let eq09 = HI.wrapping_sub(w ^ (0x09 * LO)) & HI;
    let eq0a = HI.wrapping_sub(w ^ (0x0A * LO)) & HI;
    (eq7f | (lt20 & !(eq09 | eq0a))) == 0
}

/// The measured text normalization of one piece of text: NFC, control and private-use stripping,
/// NUL and the space-like characters folded to a space, the Thai SARA AM composition and, when asked,
/// the four curly quotes folded to ASCII.
pub fn normalize_into(tables: &Tables, text: &str, fold_quotes: bool, escape_markers: bool, out: &mut String) {
    // Single pass directly into `out` avoids intermediate whole-text String allocations.
    let nfc = tables.nfc(text);
    out.reserve(nfc.len());

    let mut pending_0e4d = false;
    let emit_final = |out: &mut String, c: char| match c {
        '\u{E000}'..='\u{F8FF}' => {}
        '\u{2018}' | '\u{2019}' if fold_quotes => out.push('\''),
        '\u{201C}' | '\u{201D}' if fold_quotes => out.push('"'),
        '\u{00A0}' | '\u{1680}' | '\u{2000}'..='\u{200A}' | '\u{2028}' | '\u{2029}' | '\u{202F}' | '\u{205F}' => {
            out.push(' ')
        }
        '\u{FDD0}'..='\u{FDD6}' if escape_markers => out.push(char::from_u32(0xE000 + (c as u32 - 0xFDD0)).unwrap()),
        _ => out.push(c),
    };

    let bytes = nfc.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if !pending_0e4d && i + 8 <= bytes.len() {
            let start = i;
            while i + 8 <= bytes.len() {
                let chunk = u64::from_le_bytes(bytes[i..i + 8].try_into().unwrap());
                if !is_clean_ascii_chunk(chunk) {
                    break;
                }
                i += 8;
            }
            if i > start {
                out.push_str(&nfc[start..i]);
                continue;
            }
        }
        let b0 = bytes[i];
        if b0 < 0x80 {
            i += 1;
            if matches!(b0, 0x01..=0x08 | 0x0B..=0x1F | 0x7F) {
                continue;
            }
            if pending_0e4d {
                out.push('\u{0E4D}');
                pending_0e4d = false;
            }
            out.push(if b0 == 0 { ' ' } else { b0 as char });
            continue;
        }

        let mut chars = nfc[i..].chars();
        let mut c = chars.next().unwrap();
        i = bytes.len() - chars.as_str().len();
        if matches!(c, '\u{80}'..='\u{9F}') {
            continue;
        }
        if pending_0e4d {
            if c == '\u{0E32}' {
                pending_0e4d = false;
                c = '\u{0E33}';
            } else if c == '\u{0E4D}' {
                out.push('\u{0E4D}');
                continue;
            } else {
                out.push('\u{0E4D}');
                pending_0e4d = false;
            }
        } else if c == '\u{0E4D}' {
            pending_0e4d = true;
            continue;
        }
        emit_final(out, c);
    }

    if pending_0e4d {
        out.push('\u{0E4D}');
    }
}

/// The public `normalize`: the measured normalization without turn markers or marker escapes.
pub fn normalize(tables: &Tables, text: &str, fold_quotes: bool) -> String {
    let mut out = String::with_capacity(text.len());
    normalize_into(tables, text, fold_quotes, false, &mut out);
    out
}

/// Recognizes reserved strings in the raw text, then normalizes the ordinary text and protects the marker codepoints.
pub fn prepare(tables: &Tables, text: &str, meta: &Meta) -> String {
    let text = strip_namespace(text);
    let mut out = String::with_capacity(text.len());
    if meta.turn_markers {
        for part in split_turns(&text) {
            match part {
                Part::Text(t) => normalize_into(tables, t, meta.fold_quotes, true, &mut out),
                Part::Turn(g) => out.push(g),
            }
        }
    } else {
        normalize_into(tables, &text, meta.fold_quotes, true, &mut out);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn namespace_strip() {
        // `§` stands for the reserved namespace prefix
        let ns = |s: &str| s.replace('§', &["ant", "ml:"].concat());
        let cases = [
            ("<§x", "<x"),
            ("</§x", "</x"),
            ("<//§x", "</x"),
            ("<§§x", "<x"),
            ("<§/§x", "<x"),
            ("<§§§x", "<x"),
            ("<§§>", "<§>"),
            ("<§>", "<§>"),
            ("<§", "<§"),
            ("<§x<§y", "<x<y"),
            ("<<//§x", "<</x"),
            ("<>", "<>"),
            ("<", "<"),
            ("a<b<c", "a<b<c"),
            ("x §y", "x §y"),
            ("<§\u{1F600}", "<\u{1F600}"),
        ];
        for (src, want) in cases {
            assert_eq!(strip_namespace(&ns(src)), ns(want), "input {src:?}");
        }
        let upper = format!("<{}x", ["ANT", "ML:"].concat());
        assert_eq!(strip_namespace(&upper), "<x");
    }

    #[test]
    fn turn_split() {
        let parts = split_turns("a\n\nHuman: hi\n\nASSISTANT:x\nHuman:no");
        let kinds: Vec<String> = parts
            .iter()
            .map(|p| match p {
                Part::Text(t) => format!("T{t:?}"),
                Part::Turn(g) => format!("U{}", *g as u32),
            })
            .collect();
        assert_eq!(
            kinds,
            [
                "T\"a\\n\\n\"",
                "U64981",
                "T\" hi\\n\\n\"",
                "U64982",
                "T\"x\\nHuman:no\""
            ]
        );
    }

    #[test]
    fn folds() {
        let t = crate::unicode::tables();
        let n = |s: &str, fold: bool| normalize(t, s, fold);
        assert_eq!(n("a\u{1}b\0c\u{7f}\u{85}", true), "ab c");
        assert_eq!(n("\u{2018}x\u{2019}\u{201C}\u{201D}\u{201E}", true), "'x'\"\"\u{201E}");
        assert_eq!(n("\u{2018}x", false), "\u{2018}x");
        assert_eq!(n("a\u{a0}b\u{3000}c\u{2003}", false), "a b\u{3000}c ");
        assert_eq!(n("\u{0E4D}\u{0E32}", false), "\u{0E33}");
        assert_eq!(n("\u{0E4D}\u{E000}\u{0E32}", false), "\u{0E4D}\u{0E32}");
        assert_eq!(n("e\u{301}", false), "\u{e9}");
        assert_eq!(n("\u{1100}\u{1161}\u{11a8}", false), "\u{AC01}");
        let meta = Meta {
            message_overhead: 7,
            fold_quotes: true,
            allcaps_min: Some(4),
            frame_bow: true,
            turn_markers: true,
        };
        assert_eq!(prepare(t, "\u{fdd0}\u{fdd6}", &meta), "\u{e000}\u{e006}");
    }

    #[test]
    fn clean_ascii_chunk_swar() {
        let byte_clean = |chunk: [u8; 8]| {
            chunk
                .iter()
                .all(|&b| b < 0x80 && b != 0x7F && (b >= 0x20 || b == 0x09 || b == 0x0A))
        };
        let edge_bytes = [0x00, 0x01, 0x08, 0x09, 0x0A, 0x0B, 0x1F, 0x20, 0x7E, 0x7F, 0x80, 0xFF];
        // Every byte value in every lane against clean neighbors and dirty neighbors.
        for pos in 0..8 {
            for &fill in &[b'a', 0x09, 0x0A, 0x00, 0x7F, 0x80] {
                for b in 0u8..=255 {
                    let mut chunk = [fill; 8];
                    chunk[pos] = b;
                    assert_eq!(
                        is_clean_ascii_chunk(u64::from_le_bytes(chunk)),
                        byte_clean(chunk),
                        "chunk={chunk:02x?}"
                    );
                }
            }
        }
        // Adjacent edge pairs to catch any cross-lane borrow or carry leakage.
        for pos in 0..7 {
            for &a in &edge_bytes {
                for &b in &edge_bytes {
                    let mut chunk = [b' '; 8];
                    chunk[pos] = a;
                    chunk[pos + 1] = b;
                    assert_eq!(
                        is_clean_ascii_chunk(u64::from_le_bytes(chunk)),
                        byte_clean(chunk),
                        "pair chunk={chunk:02x?}"
                    );
                }
            }
        }
        // Deterministic pseudo-random chunks (both unrestricted and 7-bit ASCII).
        let mut rng = 0x9E37_79B9_7F4A_7C15u64;
        for step in 0..100_000u64 {
            rng ^= rng << 13;
            rng ^= rng >> 7;
            rng ^= rng << 17;
            let w = if step & 1 == 0 {
                rng & 0x7F7F_7F7F_7F7F_7F7F
            } else {
                rng
            };
            assert_eq!(is_clean_ascii_chunk(w), byte_clean(w.to_le_bytes()), "rand w={w:#018x}");
        }
    }

    #[test]
    fn normalize_and_split_turns_edges() {
        let t = crate::unicode::tables();
        // Long clean runs mixed with NUL, control chars, 0x7F, non-ASCII, and U+0E4D at all alignments.
        for pad in 0..16 {
            let p = "z".repeat(pad);
            let s =
                format!("{p}abcdefgh\t\nijklmnop\0qrstuvwx\x01\x08\x0b\x1f\x7fyz\u{0E4D}12345678\u{0E4D}\u{0E32}90");
            let expected = format!("{p}abcdefgh\t\nijklmnop qrstuvwxyz\u{0E4D}12345678\u{0E33}90");
            assert_eq!(normalize(t, &s, false), expected, "pad={pad}");
        }
        // Turn splitting edge cases matching byte-by-byte semantics.
        let cases = [
            "",
            "\n\nHuman",
            "\n\nHuman:",
            "\n\n\nHuman: a",
            "x\nHuman: a",
            "\n\nAssistant: b\n\nHuman: c",
            "prefix\n\n\n\nhuman:1\n\nassistant:2\n\n",
        ];
        for s in cases {
            let got: Vec<(bool, String)> = split_turns(s)
                .into_iter()
                .map(|p| match p {
                    Part::Text(x) => (false, x.to_string()),
                    Part::Turn(c) => (true, c.to_string()),
                })
                .collect();
            // Byte-by-byte reference
            let b = s.as_bytes();
            let mut want = Vec::new();
            let (mut last, mut i) = (0usize, 2usize);
            while i + 1 < b.len() {
                if b[i - 2] == b'\n' && b[i - 1] == b'\n' {
                    let hit = if starts_with_ci(&b[i..], b"human:") {
                        Some((6, HUMAN))
                    } else if starts_with_ci(&b[i..], b"assistant:") {
                        Some((10, ASSISTANT))
                    } else {
                        None
                    };
                    if let Some((len, glyph)) = hit {
                        want.push((false, s[last..i].to_string()));
                        want.push((true, glyph.to_string()));
                        i += len;
                        last = i;
                        continue;
                    }
                }
                i += 1;
            }
            want.push((false, s[last..].to_string()));
            assert_eq!(got, want, "split_turns mismatch for {s:?}");
        }
    }
}

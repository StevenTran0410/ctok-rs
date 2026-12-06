//! Vocabulary loading: the marker-notation parser and the model build.
use rustc_hash::{FxHashMap, FxHashSet};
use serde::de::IgnoredAny;
use serde::Deserialize;

use crate::types::*;

#[derive(Deserialize)]
struct RawMeta {
    message_overhead: u32,
    fold_quotes: bool,
    allcaps_min: Option<usize>,
    #[serde(default = "default_true")]
    frame_bow: bool,
    #[serde(default = "default_true")]
    turn_markers: bool,
}

fn default_true() -> bool {
    true
}

#[derive(Deserialize)]
struct RawDoc {
    meta: RawMeta,
    tokens: FxHashMap<String, FxHashMap<String, IgnoredAny>>,
}

#[inline]
fn hex_val(b: u8) -> Option<u8> {
    match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
    }
}

fn flush_bytes(buf: &mut Vec<u8>, out: &mut String) -> Result<(), String> {
    if !buf.is_empty() {
        let s = std::str::from_utf8(buf).map_err(|e| format!("invalid UTF-8 in ⟨0xNN⟩ run: {e}"))?;
        out.push_str(s);
        buf.clear();
    }
    Ok(())
}

/// notation.parse_marked
pub fn parse_marked(public: &str) -> Result<String, String> {
    if !public.contains('\u{27e8}') {
        return Ok(public.to_string());
    }
    const L_LEN: usize = '\u{27e8}'.len_utf8();
    const R_BYTES: &[u8] = "\u{27e9}".as_bytes();

    let mut out = String::with_capacity(public.len());
    let mut buf: Vec<u8> = Vec::new();
    let mut i = 0;

    while i < public.len() {
        let tail = &public[i..];
        if tail.starts_with('\u{27e8}') {
            let rest = &tail[L_LEN..];
            let matched = if let Some(rest_after) = rest.strip_prefix("bow\u{27e9}") {
                flush_bytes(&mut buf, &mut out)?;
                out.push(BOW);
                Some(tail.len() - rest_after.len())
            } else if let Some(rest_after) = rest.strip_prefix("eow\u{27e9}") {
                flush_bytes(&mut buf, &mut out)?;
                out.push(EOW);
                Some(tail.len() - rest_after.len())
            } else if let Some(rest_after) = rest.strip_prefix("shift\u{27e9}") {
                flush_bytes(&mut buf, &mut out)?;
                out.push(SHIFT);
                Some(tail.len() - rest_after.len())
            } else if let Some(rest_after) = rest.strip_prefix("caps\u{27e9}") {
                flush_bytes(&mut buf, &mut out)?;
                out.push(CAPS);
                Some(tail.len() - rest_after.len())
            } else if let Some(rest_after) = rest.strip_prefix("human\u{27e9}") {
                flush_bytes(&mut buf, &mut out)?;
                out.push(HUMAN);
                Some(tail.len() - rest_after.len())
            } else if let Some(rest_after) = rest.strip_prefix("assistant\u{27e9}") {
                flush_bytes(&mut buf, &mut out)?;
                out.push(ASSISTANT);
                Some(tail.len() - rest_after.len())
            } else if let Some(rest_after) = rest.strip_prefix("pad\u{27e9}") {
                // The padding atom has no glyph: it stays as the literal 5-character string.
                flush_bytes(&mut buf, &mut out)?;
                out.push_str("\u{27e8}pad\u{27e9}");
                Some(tail.len() - rest_after.len())
            } else {
                let rb = rest.as_bytes();
                if rb.len() >= 4 + R_BYTES.len()
                    && rb[0] == b'0'
                    && rb[1] == b'x'
                    && rb[4..4 + R_BYTES.len()] == *R_BYTES
                {
                    if let (Some(hi), Some(lo)) = (hex_val(rb[2]), hex_val(rb[3])) {
                        buf.push((hi << 4) | lo);
                        Some(L_LEN + 4 + R_BYTES.len())
                    } else {
                        None
                    }
                } else {
                    None
                }
            };
            if let Some(advance) = matched {
                i += advance;
            } else {
                flush_bytes(&mut buf, &mut out)?;
                out.push('\u{27e8}');
                i += L_LEN;
            }
        } else {
            flush_bytes(&mut buf, &mut out)?;
            let next = tail.find('\u{27e8}').unwrap_or(tail.len());
            out.push_str(&tail[..next]);
            i += next;
        }
    }
    flush_bytes(&mut buf, &mut out)?;
    Ok(out)
}

fn parse_python_hex(s: &str) -> Result<Vec<u8>, String> {
    let mut out = Vec::with_capacity(s.len() / 2);
    let b = s.as_bytes();
    let mut i = 0;
    while i < b.len() {
        // bytes.fromhex skips ASCII whitespace between byte pairs, never mid-pair.
        if matches!(b[i], b' ' | b'\t' | b'\n' | b'\r' | 0x0b | 0x0c) {
            i += 1;
            continue;
        }
        if i + 1 >= b.len() {
            return Err(format!("odd-length hex in bytes_fallback: {s}"));
        }
        let hi = hex_val(b[i]).ok_or_else(|| format!("invalid hex in bytes_fallback: {s}"))?;
        let lo = hex_val(b[i + 1]).ok_or_else(|| format!("invalid hex in bytes_fallback: {s}"))?;
        out.push((hi << 4) | lo);
        i += 2;
    }
    Ok(out)
}

fn valid_utf8_prefix(bs: &[u8]) -> bool {
    matches!(std::str::from_utf8(bs), Err(e) if e.valid_up_to() == 0 && e.error_len().is_none())
}

fn is_canonical_lower_hex(s: &str) -> bool {
    s.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
}

/// Builds the model of `family` ("v3", "v4.7" or "v4.8") from the bytes of its vocabulary file (pieces_v3.json / pieces_v4_7.json).
pub fn build_model(family: &str, doc: &[u8]) -> Result<Model, String> {
    if !matches!(family, "v3" | "v4.7" | "v4.8") {
        return Err(format!("unknown Claude tokenizer family: {family}"));
    }
    let raw: RawDoc = serde_json::from_slice(doc).map_err(|e| format!("failed to parse vocabulary JSON: {e}"))?;

    let mut meta = Meta {
        message_overhead: raw.meta.message_overhead,
        fold_quotes: raw.meta.fold_quotes,
        allcaps_min: raw.meta.allcaps_min,
        frame_bow: raw.meta.frame_bow,
        turn_markers: raw.meta.turn_markers,
    };
    if family == "v4.8" {
        meta.message_overhead = 6;
        meta.frame_bow = false;
        meta.turn_markers = false;
    }

    let prefixes = raw
        .tokens
        .get("bytes_fallback")
        .ok_or_else(|| "vocabulary JSON missing tokens.bytes_fallback".to_string())?;
    let contractions = raw
        .tokens
        .get("contractions")
        .ok_or_else(|| "vocabulary JSON missing tokens.contractions".to_string())?;

    let mut trie = Trie::new();
    let mut unit_pieces = CharSet::new();
    let mut byte_tokens: FxHashSet<u64> = FxHashSet::default();

    for (group, ps) in &raw.tokens {
        if group == "bytes_fallback" {
            continue;
        }
        for key in ps.keys() {
            let parsed = parse_marked(key)?;
            let mut chars = parsed.chars();
            if let (Some(c), None) = (chars.next(), chars.next()) {
                if !is_marker_glyph(c) {
                    unit_pieces.insert(c);
                    let mut buf = [0u8; 4];
                    byte_tokens.insert(byte_token_key(c.encode_utf8(&mut buf).as_bytes()));
                }
            }
            trie.insert_piece(&parsed);
        }
    }

    for cn in contractions.keys() {
        // Contraction pieces in the marked stream glue EOW onto the raw key.
        trie.insert_reversed(std::iter::once(EOW).chain(cn.chars().rev()));
    }

    for key in prefixes.keys() {
        let bs = parse_python_hex(key)?;
        if !valid_utf8_prefix(&bs) {
            return Err(format!("bytes_fallback has non-prefix entry: {key}"));
        }
        // Only canonical lowercase hex can match ByteFloor's `.hex()` lookup.
        if is_canonical_lower_hex(key) {
            byte_tokens.insert(byte_token_key(&bs));
        }
    }

    Ok(Model::new(family, meta, trie, unit_pieces, byte_tokens))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Deserialize)]
    struct GoldenMeta {
        message_overhead: u32,
        fold_quotes: bool,
        allcaps_min: Option<usize>,
        frame_bow: bool,
        turn_markers: bool,
    }

    #[derive(Deserialize)]
    struct GoldenFamily {
        meta: GoldenMeta,
        vocab_len: usize,
        unit_pieces_len: usize,
        byte_tokens_len: usize,
        bytes_fallback_len: usize,
        pieces: Vec<String>,
        non_pieces: Vec<String>,
        char_costs: Vec<(char, u32)>,
    }

    #[derive(Deserialize)]
    struct Golden {
        families: FxHashMap<String, GoldenFamily>,
        parse_marked_pairs: Vec<(String, String)>,
    }

    fn load_golden() -> Golden {
        let raw = include_str!("../tests/data/ctok_vocab_golden.json");
        serde_json::from_str(raw).expect("valid golden json")
    }

    fn trie_contains(trie: &Trie, piece: &str) -> bool {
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

    fn engine_char_cost(model: &Model, ch: char) -> u32 {
        let c = unescape(ch);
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

    fn count_doc_vocab(doc: &[u8]) -> (FxHashSet<String>, usize) {
        let raw: RawDoc = serde_json::from_slice(doc).unwrap();
        let mut vocab: FxHashSet<String> = FxHashSet::default();
        for (group, ps) in &raw.tokens {
            if group == "bytes_fallback" {
                continue;
            }
            for k in ps.keys() {
                vocab.insert(parse_marked(k).unwrap());
            }
        }
        for cn in raw.tokens["contractions"].keys() {
            let mut s = cn.clone();
            s.push(EOW);
            vocab.insert(s);
        }
        let bf_len = raw.tokens["bytes_fallback"].len();
        (vocab, bf_len)
    }

    #[test]
    fn golden_parse_marked() {
        let golden = load_golden();
        assert_eq!(golden.parse_marked_pairs.len(), 300);
        for (pub_s, expected) in &golden.parse_marked_pairs {
            let got = parse_marked(pub_s).unwrap_or_else(|e| panic!("failed on {pub_s:?}: {e}"));
            assert_eq!(&got, expected, "mismatch for {pub_s:?}");
        }
        for bad in [
            "\u{27e8}0xc3\u{27e9}",
            "\u{27e8}0xc3\u{27e9}a",
            "\u{27e8}0xff\u{27e9}",
            "\u{27e8}0xed\u{27e9}\u{27e8}0xa0\u{27e9}\u{27e8}0x80\u{27e9}",
        ] {
            assert!(parse_marked(bad).is_err(), "expected error for {bad:?}");
        }
    }

    #[test]
    fn tiny_hand_made_doc() {
        let doc = br#"{
            "meta": {"message_overhead": 9, "fold_quotes": true, "allcaps_min": 4},
            "tokens": {
                "word_pieces": {
                    "\u27e8bow\u27e9the\u27e8eow\u27e9": {},
                    "\u27e80xc3\u27e9\u27e80xa9\u27e9": {},
                    "\u27e8pad\u27e9": {}
                },
                "markers": {
                    "\u27e8bow\u27e9": {},
                    "\u27e8eow\u27e9": {}
                },
                "contractions": {
                    "'d": {}
                },
                "bytes_fallback": {
                    "e0a4": {},
                    "E0A5": {},
                    "c3 ": {}
                }
            }
        }"#;

        let m = build_model("v3", doc).expect("v3 builds");
        assert_eq!(m.meta.message_overhead, 9);
        assert!(m.meta.fold_quotes);
        assert_eq!(m.meta.allcaps_min, Some(4));
        assert!(m.meta.frame_bow);
        assert!(m.meta.turn_markers);

        // unit_pieces includes 'é' from ⟨0xc3⟩⟨0xa9⟩, excludes markers and 5-char ⟨pad⟩
        assert!(m.unit_pieces.contains('é'));
        assert!(!m.unit_pieces.contains(BOW));
        assert!(!m.unit_pieces.contains(EOW));
        assert_eq!(m.unit_pieces.len(), 1);

        // byte_tokens: 'é' (c3a9) + canonical lowercase "e0a4"; uppercase/spaced keys excluded
        assert!(m.byte_tokens.contains(&byte_token_key(&[0xc3, 0xa9])));
        assert!(m.byte_tokens.contains(&byte_token_key(&[0xe0, 0xa4])));
        assert!(!m.byte_tokens.contains(&byte_token_key(&[0xe0, 0xa5])));
        assert!(!m.byte_tokens.contains(&byte_token_key(&[0xc3])));
        assert_eq!(m.byte_tokens.len(), 2);

        // trie membership including raw contraction + EOW and literal ⟨pad⟩
        assert!(trie_contains(&m.trie, "\u{fdd0}the\u{fdd1}"));
        assert!(trie_contains(&m.trie, "é"));
        assert!(trie_contains(&m.trie, "\u{27e8}pad\u{27e9}"));
        assert!(trie_contains(&m.trie, "\u{fdd0}"));
        assert!(trie_contains(&m.trie, "\u{fdd1}"));
        assert!(trie_contains(&m.trie, "'d"));
        assert!(trie_contains(&m.trie, "'d\u{fdd1}"));
        assert!(!trie_contains(&m.trie, "the"));

        // char_cost on covered vs prefix-covered vs uncovered
        assert_eq!(char_cost(&m, 'é'), 1);
        assert_eq!(char_cost(&m, 'अ'), 2); // U+0905 = e0 a4 85 -> prefix e0a4 (1) + 85 (1)
        assert_eq!(char_cost(&m, '॔'), 3); // U+0954 = e0 a5 94 -> E0A5 not canonical -> 3 bytes
        assert_eq!(char_cost(&m, '中'), 3);
        assert_eq!(char_cost(&m, '😀'), 4);

        // v4.8 overrides
        let m48 = build_model("v4.8", doc).expect("v4.8 builds");
        assert_eq!(m48.meta.message_overhead, 6);
        assert!(!m48.meta.frame_bow);
        assert!(!m48.meta.turn_markers);
        assert!(m48.meta.fold_quotes);
        assert_eq!(m48.meta.allcaps_min, Some(4));

        // Invalid family
        assert!(build_model("v2", doc).is_err());

        // Invalid bytes_fallback entries
        for bad_hex in ["", "00", "80", "c0", "e080", "eda0", "f490", "e0a485", "zz", "e0a"] {
            let bad_doc = format!(
                r#"{{"meta":{{"message_overhead":7,"fold_quotes":true,"allcaps_min":null}},"tokens":{{"contractions":{{}},"bytes_fallback":{{"{bad_hex}":{{}}}}}}}}"#
            );
            assert!(
                build_model("v3", bad_doc.as_bytes()).is_err(),
                "expected error for bytes_fallback key {bad_hex:?}"
            );
        }
    }

    #[test]
    fn real_vocab_matches_golden() {
        let v3_bytes: &[u8] = include_bytes!("../data/pieces_v3.json");
        let v47_bytes: &[u8] = include_bytes!("../data/pieces_v4_7.json");
        let golden = load_golden();

        let specs = [("v3", v3_bytes), ("v4.7", v47_bytes), ("v4.8", v47_bytes)];

        for (fam, doc_bytes) in specs {
            let gf = &golden.families[fam];
            let t0 = std::time::Instant::now();
            let model = build_model(fam, doc_bytes).expect("build_model");
            let elapsed = t0.elapsed();
            eprintln!("build_model({fam}) elapsed: {elapsed:?}");

            assert_eq!(model.meta.message_overhead, gf.meta.message_overhead, "{fam} overhead");
            assert_eq!(model.meta.fold_quotes, gf.meta.fold_quotes, "{fam} fold_quotes");
            assert_eq!(model.meta.allcaps_min, gf.meta.allcaps_min, "{fam} allcaps_min");
            assert_eq!(model.meta.frame_bow, gf.meta.frame_bow, "{fam} frame_bow");
            assert_eq!(model.meta.turn_markers, gf.meta.turn_markers, "{fam} turn_markers");

            assert_eq!(model.unit_pieces.len(), gf.unit_pieces_len, "{fam} unit_pieces_len");
            assert_eq!(model.byte_tokens.len(), gf.byte_tokens_len, "{fam} byte_tokens_len");

            let (vocab, bf_len) = count_doc_vocab(doc_bytes);
            assert_eq!(vocab.len(), gf.vocab_len, "{fam} vocab_len");
            assert_eq!(bf_len, gf.bytes_fallback_len, "{fam} bytes_fallback_len");
            for piece in &vocab {
                assert!(trie_contains(&model.trie, piece), "{fam} missing piece in trie");
            }

            for piece in &gf.pieces {
                assert!(
                    trie_contains(&model.trie, piece),
                    "{fam} sampled piece missing: {piece:?}"
                );
            }
            for non_piece in &gf.non_pieces {
                assert!(
                    !trie_contains(&model.trie, non_piece),
                    "{fam} non-piece matched: {non_piece:?}"
                );
            }

            for &(ch, expected_cost) in &gf.char_costs {
                assert_eq!(
                    engine_char_cost(&model, ch),
                    expected_cost,
                    "{fam} engine_char_cost mismatch for U+{:04X}",
                    ch as u32
                );
                // types::char_cost includes unit_floor's marker-glyph shortcut (1), while engine.char_cost prices them by bytes (3).
                let expected_types = if is_marker_glyph(ch) { 1 } else { expected_cost };
                assert_eq!(
                    char_cost(&model, ch),
                    expected_types,
                    "{fam} types::char_cost mismatch for U+{:04X}",
                    ch as u32
                );
            }
        }
    }
}

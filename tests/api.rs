use ctok_rs::{
    counter, token_count, token_counts, unicode_provenance, Error, Family, TokenCounter, PIECES_V3_SHA256,
    PIECES_V4_7_SHA256, UPSTREAM_CTOK_VERSION,
};

const _: () = {
    fn assert_send_sync<T: Send + Sync>() {}
    let _ = assert_send_sync::<TokenCounter>;
    let _ = assert_send_sync::<Family>;
    let _ = assert_send_sync::<Error>;
};

const FAMILIES: [Family; 3] = [Family::V3, Family::V4_7, Family::V4_8];

#[test]
fn reference_counts() {
    assert_eq!(token_count("", "3.0").unwrap(), 8);
    assert_eq!(token_count("", "4.7").unwrap(), 12);
    assert_eq!(token_count("", "4.8").unwrap(), 6);

    assert_eq!(token_count("hello, world", "3.0").unwrap(), 10);
    assert_eq!(token_count("hello, world", "4.7").unwrap(), 15);
    assert_eq!(token_count("hello, world", "4.8").unwrap(), 10);
}

#[test]
fn version_routing() {
    let valid = [
        ("3", Family::V3),
        ("3.0", Family::V3),
        ("4.6", Family::V3),
        ("4.7", Family::V4_7),
        ("4.7.1", Family::V4_7),
        ("4.8", Family::V4_8),
        ("4.10", Family::V4_8),
        ("5", Family::V4_8),
        ("5.0", Family::V4_8),
    ];
    for (version, expected) in valid {
        assert_eq!(Family::from_version(version).unwrap(), expected, "{version:?}");
    }

    assert_eq!(Family::V3.name(), "v3");
    assert_eq!(Family::V4_7.name(), "v4.7");
    assert_eq!(Family::V4_8.name(), "v4.8");

    for invalid in ["", "2.9", "abc", "4..7", "-1"] {
        assert!(Family::from_version(invalid).is_err(), "{invalid:?}");
    }
}

#[test]
fn token_counter_and_batch() {
    let inputs = ["", "hello, world", "12345", "a\nb\nc"];
    for (family, version, overhead) in [
        (Family::V3, "3.0", 7usize),
        (Family::V4_7, "4.7", 11usize),
        (Family::V4_8, "4.8", 6usize),
    ] {
        let owned = TokenCounter::new(family).unwrap();
        let via_version = TokenCounter::for_version(version).unwrap();
        assert_eq!(owned.family(), family);
        assert_eq!(via_version.family(), family);
        assert_eq!(owned.message_overhead(), overhead);

        let mapped: Vec<usize> = inputs.iter().map(|s| owned.count(s)).collect();
        assert_eq!(owned.count_batch(&inputs), mapped);
        assert_eq!(via_version.count_batch(&inputs), mapped);
    }

    let batch = token_counts(&["a", "b"], "4.7").unwrap();
    assert_eq!(
        batch,
        vec![token_count("a", "4.7").unwrap(), token_count("b", "4.7").unwrap(),]
    );
    assert!(token_counts::<&str>(&[], "4.8").unwrap().is_empty());
}

#[test]
fn counter_cache_returns_same_instance() {
    for family in FAMILIES {
        let first = counter(family).unwrap();
        let second = counter(family).unwrap();
        assert!(std::ptr::eq(first, second), "{family:?}");
    }
}

#[test]
fn send_sync_multithreaded_counting() {
    let samples: Vec<String> = (0..64)
        .map(|i| format!("Thread sample #{i}: hello, world! 12345 日本語"))
        .collect();

    for family in FAMILIES {
        let shared = TokenCounter::new(family).unwrap();
        let expected = shared.count_batch(&samples);

        let chunk_size = samples.len() / 4;
        let mut collected = Vec::with_capacity(samples.len());

        std::thread::scope(|scope| {
            let handles: Vec<_> = samples
                .chunks(chunk_size)
                .map(|chunk| {
                    let c = &shared;
                    scope.spawn(move || c.count_batch(chunk))
                })
                .collect();
            for h in handles {
                collected.extend(h.join().unwrap());
            }
        });

        assert_eq!(collected, expected, "{family:?}");
    }
}

#[test]
fn threaded_batch_equals_serial() {
    // One huge text among many tiny ones, newline tails, non-ASCII and empties; well over the serial threshold.
    let mut texts: Vec<String> = (0..4000)
        .map(|i| format!("Sample #{i}: hello, world! 12345 日本語\n\n{}", "ab ".repeat(i % 40)))
        .collect();
    texts.insert(17, "x".repeat(300_000));
    texts.push(String::new());
    texts.push("\n".repeat(50));
    assert!(texts.iter().map(String::len).sum::<usize>() > ctok_rs::PARALLEL_MIN_BYTES);

    for family in FAMILIES {
        let c = TokenCounter::new(family).unwrap();
        let serial = c.count_batch(&texts);
        for threads in [0, 1, 2, 3, 8, 64] {
            assert_eq!(
                c.count_batch_threads(&texts, threads),
                serial,
                "{family:?} threads={threads}"
            );
        }
        let small = &texts[..5];
        assert_eq!(c.count_batch_threads(small, 8), c.count_batch(small));
        assert!(c.count_batch_threads::<&str>(&[], 8).is_empty());
    }
    let via_version = ctok_rs::token_counts_threads(&texts, "4.7", 4).unwrap();
    assert_eq!(via_version, token_counts(&texts, "4.7").unwrap());
}

#[test]
fn memory_bytes_is_reported() {
    let v3 = ctok_rs::memory_bytes("3.0").unwrap();
    let v47 = ctok_rs::memory_bytes("4.7").unwrap();
    assert!(v3 > 100_000 && v3 < 64 * 1024 * 1024, "{v3}");
    assert!(v47 > 100_000 && v47 < 64 * 1024 * 1024, "{v47}");
    assert!(v3 > v47, "the v3 vocabulary has more pieces than v4.7");
    assert_eq!(ctok_rs::memory_bytes("4.8").unwrap(), v47);
    assert!(ctok_rs::memory_bytes("2.9").is_err());
}

#[test]
fn error_display_unknown_version() {
    let err = token_count("hello", "2.9").unwrap_err();
    assert_eq!(err, Error::UnknownVersion("2.9".to_string()));
    let msg = err.to_string();
    assert!(msg.contains("2.9"), "unexpected display text: {msg}");
    let as_std_err: &dyn std::error::Error = &err;
    assert!(!as_std_err.to_string().is_empty());
}

#[test]
fn normalize_and_marked_stream() {
    let v3 = counter(Family::V3).unwrap();
    assert_eq!(
        v3.normalize("\u{2018}hello\u{2019} \u{201c}world\u{201d}"),
        "'hello' \"world\""
    );
    assert_eq!(v3.normalize("e\u{0301}"), "\u{00e9}");
    assert_eq!(
        v3.marked_stream("hello, world"),
        "\u{27e8}bow\u{27e9}hello\u{27e8}eow\u{27e9},\u{27e8}eow\u{27e9}\u{27e8}bow\u{27e9}world\u{27e8}eow\u{27e9}"
    );

    assert_eq!(
        v3.marked_stream("Hello WORLD"),
        "\u{27e8}shift\u{27e9}\u{27e8}bow\u{27e9}hello\u{27e8}eow\u{27e9}\u{27e8}caps\u{27e9}\u{27e8}bow\u{27e9}world\u{27e8}eow\u{27e9}"
    );

    let v4_8 = counter(Family::V4_8).unwrap();
    assert_eq!(
        v4_8.marked_stream("Hello WORLD"),
        "\u{27e8}shift\u{27e9}\u{27e8}bow\u{27e9}hello\u{27e8}eow\u{27e9}\u{27e8}bow\u{27e9}WORLD\u{27e8}eow\u{27e9}"
    );
}

#[test]
fn embedded_pins_and_provenance() {
    assert_eq!(UPSTREAM_CTOK_VERSION, "1.4.0");
    for pin in [PIECES_V3_SHA256, PIECES_V4_7_SHA256] {
        assert_eq!(pin.len(), 64);
        assert!(pin.chars().all(|c| matches!(c, '0'..='9' | 'a'..='f')));
    }

    let prov = unicode_provenance();
    assert!(prov.starts_with('{') && prov.ends_with('}'));
    assert!(prov.contains("\"unicodedata\""));
}

#[test]
fn non_ascii_inputs_stable_and_no_panic() {
    let tricky = [
        "中文テスト漢字",
        "😀🎉👨\u{200d}👩\u{200d}👧⚖\u{fe0f}",
        "e\u{0301}a\u{0323}\u{0301}\u{0301}\u{0345}",
        "\u{1100}\u{1161}\u{11a8}한국어",
        "\x01\x07\x1b\x7f\u{0085}",
        "\0abc\0",
    ];

    for (family, version) in [(Family::V3, "3.0"), (Family::V4_7, "4.7"), (Family::V4_8, "4.8")] {
        let c = counter(family).unwrap();
        for text in tricky {
            let first = c.count(text);
            let second = c.count(text);
            assert_eq!(first, second);
            assert_eq!(token_count(text, version).unwrap(), first);
            assert!(first >= c.message_overhead());
        }
    }
}

#[test]
fn large_input_completes() {
    let large = "abcd1234 ".repeat(120_000);
    assert!(large.chars().count() >= 1_000_000);

    let c = counter(Family::V4_8).unwrap();
    let count = c.count(&large);
    assert!(count > c.message_overhead());
}

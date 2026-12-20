// SPDX-License-Identifier: Zlib

//! Deterministic mutation fuzzing and stress tests. No `cargo-fuzz`: libFuzzer needs a nightly
//! toolchain and is not practical on the development machine (Windows, MSVC). This uses a seeded
//! generator so a failure is reproducible from the printed seed.

use std::time::Instant;
use v2_lexer::{check_invariants, lex};

const CORPUS: &[&str] = &[
    "pub component Counter:\n    state count = 0\n\n    view:\n        Column gap = 8:\n            Text t(\"counter_label\", n = count)\n            Button t\"Add\":\n                on click:\n                    count += 1\n",
    "async fn download(url: Text) -> Text fails NetError:\n    let r = await http.get(url)\n    return r.body\n",
    "match value:\n    0:\n        show(\"zero\")\n    1..9:\n        show(\"few\")\n    _:\n        show(\"many\")\n",
    "shared type Cache:\n    data: Map[Text, Text] = {}\n\n    pub fn read(self, key: Text) -> Text?:\n        return data[key]\n",
    "let s = \"\"\"multi\n  line {x} \"q\"\n\"\"\"\nlet t = \"a {f(\"x {g(\"y\")}\")} b\"\n",
    "let total = a +\n    b and\n    c,\n    d\nlet l = [1,\n  2,\n    3]\n# comment\n## doc\n",
    "extern rust \"my_extension\":\n    pub fn fast_hash(data: Bytes) -> Bytes\n    pub ref type Decoder:\n        pub fn next(mut self) -> Bytes?\n",
    "if a:\r\n    b\r\nelse:\r\n    c\r\n",
    "view on android, ios:\n    Column:\n        Text \"x\"\n\tbad\n",
];

const ALPHABET: &[u8] = b" \t\r\n\"{}()[]:#,+\\!_.0123456789abtnorfi\x80\xc3\xf0\xff";

struct Rng(u64);
impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }
    fn below(&mut self, n: usize) -> usize {
        usize::try_from(self.next() % (n.max(1) as u64)).unwrap_or(0)
    }
}

fn check(bytes: &[u8], seed: u64) {
    let Ok(text) = std::str::from_utf8(bytes) else { return };
    if let Ok(tokens) = lex(text) {
        let offset = if text.starts_with('\u{feff}') { 3 } else { 0 };
        let bad = check_invariants(&tokens, text.len());
        assert!(bad.is_none(), "seed {seed}: {bad:?} for {text:?} (bom offset {offset})");
    }
}

#[test]
fn mutation_fuzz_never_panics_and_keeps_invariants() {
    let mut total = 0u64;
    for seed in 1..=600u64 {
        let mut rng = Rng(seed.wrapping_mul(0x9e37_79b9_7f4a_7c15) | 1);
        for _ in 0..1000 {
            let mut bytes = CORPUS[rng.below(CORPUS.len())].as_bytes().to_vec();
            for _ in 0..=rng.below(6) {
                if bytes.is_empty() {
                    break;
                }
                let at = rng.below(bytes.len());
                match rng.below(4) {
                    0 => bytes[at] = ALPHABET[rng.below(ALPHABET.len())],
                    1 => bytes.insert(at, ALPHABET[rng.below(ALPHABET.len())]),
                    2 => {
                        bytes.remove(at);
                    }
                    _ => {
                        let end = (at + rng.below(20)).min(bytes.len());
                        let chunk = bytes[at..end].to_vec();
                        bytes.splice(at..at, chunk);
                    }
                }
            }
            check(&bytes, seed);
            total += 1;
        }
    }
    assert_eq!(total, 600_000);
}

#[test]
fn random_byte_soup_never_panics() {
    let mut rng = Rng(0x1234_5678_9abc_def1);
    for _ in 0..200_000 {
        let len = rng.below(80);
        let bytes: Vec<u8> = (0..len).map(|_| ALPHABET[rng.below(ALPHABET.len())]).collect();
        check(&bytes, 0);
    }
}

#[test]
fn every_prefix_of_the_corpus_is_handled() {
    for src in CORPUS {
        for end in 0..=src.len() {
            if src.is_char_boundary(end) {
                check(&src.as_bytes()[..end], 0);
            }
        }
    }
}

#[test]
fn adversarial_inputs_stay_linear() {
    let big = "if a:\n    b\n".repeat(200_000); // ~2.6 MB
    let t = Instant::now();
    assert!(lex(&big).is_ok());
    let blocks = t.elapsed();

    let parens = "(".repeat(1_000_000);
    let t = Instant::now();
    assert!(lex(&parens).is_err());
    let unclosed = t.elapsed();

    let long_line = format!("let x = \"{}\"\n", "a".repeat(5_000_000));
    let t = Instant::now();
    assert!(lex(&long_line).is_ok());
    let long = t.elapsed();

    let many_comments = "#\n".repeat(1_000_000);
    let t = Instant::now();
    assert!(lex(&many_comments).is_ok());
    let comments = t.elapsed();

    println!("2.6MB blocks {blocks:?}, 1M parens {unclosed:?}, 5MB string {long:?}, 1M comments {comments:?}");
    for d in [blocks, unclosed, long, comments] {
        assert!(d.as_secs_f64() < 2.0, "too slow: {d:?}");
    }
}

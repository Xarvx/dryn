// SPDX-License-Identifier: Zlib

//! Hard cases for the lexer. Each case states the exact expected tokens or error kind.

use dryn_dscript::lexer::{ErrorKind, Kind, Token, lex};

fn ok(src: &str, expected: &str) {
    match lex(src) {
        Ok(tokens) => {
            assert_eq!(render(&tokens, src, false), expected, "source: {src:?}");
            assert_eq!(
                check_invariants(&tokens, src.len()),
                None,
                "source: {src:?}"
            );
        }
        Err(e) => panic!("expected tokens for {src:?}, got error {e}"),
    }
}

fn ok_c(src: &str, expected: &str) {
    let tokens = lex(src).unwrap_or_default();
    assert_eq!(render(&tokens, src, true), expected, "source: {src:?}");
}

fn err(src: &str, kind: ErrorKind) {
    match lex(src) {
        Ok(tokens) => panic!(
            "expected {kind:?} for {src:?}, got {}",
            render(&tokens, src, true)
        ),
        Err(e) => assert_eq!(e.kind, kind, "source: {src:?} ({e})"),
    }
}

fn err_at(src: &str, kind: ErrorKind, line: u32, col: u32) {
    match lex(src) {
        Ok(_) => panic!("expected an error for {src:?}"),
        Err(e) => assert_eq!(
            (e.kind, e.line, e.col),
            (kind, line, col),
            "source: {src:?}"
        ),
    }
}

/// Renders tokens as a compact string for tests: `let x = #1 NL EOF`.
fn render(tokens: &[Token], src: &str, with_comments: bool) -> String {
    let src = src.strip_prefix('\u{feff}').unwrap_or(src);
    let mut out = Vec::new();
    for t in tokens {
        let text = &src[t.start..t.end];
        let s = match t.kind {
            Kind::Ident => text.to_owned(),
            Kind::Keyword(k) | Kind::Punct(k) => k.to_owned(),
            Kind::Int => format!("#{text}"),
            Kind::Float => format!("#f{text}"),
            Kind::Str => format!("S[{text}]"),
            Kind::TStr => format!("T[{text}]"),
            Kind::Bytes => format!("B[{text}]"),
            Kind::Newline => "NL".to_owned(),
            Kind::Indent => "IND".to_owned(),
            Kind::Dedent => "DED".to_owned(),
            Kind::Comment if with_comments => "C".to_owned(),
            Kind::DocComment if with_comments => "DOC".to_owned(),
            Kind::Comment | Kind::DocComment => continue,
            Kind::Eof => "EOF".to_owned(),
        };
        out.push(s);
    }
    out.join(" ")
}

/// Checks structural invariants of a successful token stream. Returns a description of the
/// first violation.
fn check_invariants(tokens: &[Token], src_len: usize) -> Option<String> {
    let mut depth: i64 = 0;
    let mut prev_end = 0usize;
    let mut prev_sig: Option<Kind> = None;
    for (n, t) in tokens.iter().enumerate() {
        if t.start > t.end || t.end > src_len {
            return Some(format!("token {n} has a bad span"));
        }
        if t.start < prev_end {
            return Some(format!("token {n} starts before the previous one ends"));
        }
        prev_end = t.start;
        match t.kind {
            Kind::Indent => {
                depth += 1;
                if prev_sig != Some(Kind::Newline) {
                    return Some("INDENT must follow NL".to_owned());
                }
                let nl = tokens[..n].iter().rposition(|x| x.kind == Kind::Newline);
                let before_nl = nl.and_then(|k| {
                    tokens[..k]
                        .iter()
                        .rev()
                        .find(|x| !matches!(x.kind, Kind::Comment | Kind::DocComment))
                });
                if before_nl.map(|x| x.kind) != Some(Kind::Punct(":")) {
                    return Some("INDENT must follow a line ending in `:`".to_owned());
                }
            }
            Kind::Dedent => {
                depth -= 1;
                if depth < 0 {
                    return Some("DEDENT without INDENT".to_owned());
                }
            }
            Kind::Eof if n + 1 != tokens.len() => return Some("EOF is not last".to_owned()),
            _ => {}
        }
        if !matches!(t.kind, Kind::Comment | Kind::DocComment) {
            prev_sig = Some(t.kind);
        }
    }
    if depth != 0 {
        return Some("unbalanced INDENT/DEDENT".to_owned());
    }
    if tokens.last().map(|t| t.kind) != Some(Kind::Eof) {
        return Some("stream does not end with EOF".to_owned());
    }
    None
}

// ---- basic layout ----

#[test]
fn c01_simple_statement() {
    ok("let x = 1\n", "let x = #1 NL EOF");
}
#[test]
fn c02_no_trailing_newline() {
    ok("let x = 1", "let x = #1 NL EOF");
}
#[test]
fn c03_block() {
    ok("if a:\n    b\n", "if a : NL IND b NL DED EOF");
}
#[test]
fn c04_two_levels_dedent_together() {
    ok(
        "if a:\n    if b:\n        c\nd\n",
        "if a : NL IND if b : NL IND c NL DED DED d NL EOF",
    );
}
#[test]
fn c05_one_line_block() {
    ok("if done: exit()\n", "if done : exit ( ) NL EOF");
}
#[test]
fn c06_one_line_block_cannot_have_body() {
    err("if done: exit()\n    more\n", ErrorKind::UnexpectedIndent);
}
#[test]
fn c07_type_annotation_is_not_a_block() {
    ok("let x: Int = 3\n", "let x : Int = #3 NL EOF");
}
#[test]
fn c08_tab_indent() {
    err("if a:\n\tb\n", ErrorKind::Tab);
}
#[test]
fn c09_tab_inside_code() {
    err("let x =\t1\n", ErrorKind::Tab);
}
#[test]
fn c10_two_space_indent() {
    err("if a:\n  b\n", ErrorKind::BadIndent);
}
#[test]
fn c11_six_space_indent() {
    err("if a:\n      b\n", ErrorKind::BadIndent);
}
#[test]
fn c12_indent_jumps_two_levels() {
    err("if a:\n        b\n", ErrorKind::UnexpectedIndent);
}
#[test]
fn c13_colon_without_body() {
    err("if a:\nb\n", ErrorKind::ExpectedIndent);
}
#[test]
fn c14_colon_at_eof() {
    err("if a:", ErrorKind::ExpectedIndent);
    err("if a:\n", ErrorKind::ExpectedIndent);
}
#[test]
fn c15_blank_lines_do_not_matter() {
    ok(
        "if a:\n\n    b\n\n\n    c\n\nd\n",
        "if a : NL IND b NL c NL DED d NL EOF",
    );
}
#[test]
fn c16_comment_only_lines_ignore_indentation() {
    ok(
        "if a:\n# at column 0\n    b\n  # odd\n    c\n",
        "if a : NL IND b NL c NL DED EOF",
    );
}
#[test]
fn c17_doc_comment_kind() {
    ok_c(
        "## doc\n# plain\nlet x = 1 # tail\n",
        "DOC C let x = #1 C NL EOF",
    );
}
#[test]
fn c18_comment_after_colon_still_opens_block() {
    ok("if a: # why\n    b\n", "if a : NL IND b NL DED EOF");
}
#[test]
fn c19_trailing_spaces_after_colon() {
    ok("if a:   \n    b\n", "if a : NL IND b NL DED EOF");
}
#[test]
fn c20_else_chain() {
    ok(
        "if a:\n    b\nelif c:\n    d\nelse:\n    e\n",
        "if a : NL IND b NL DED elif c : NL IND d NL DED else : NL IND e NL DED EOF",
    );
}

// ---- continuation ----

#[test]
fn c21_brackets_span_lines() {
    ok("f(a,\n      b,\n  c)\n", "f ( a , b , c ) NL EOF");
}
#[test]
fn c22_comma_continuation_outside_brackets() {
    ok("let a = 1,\n   2\n", "let a = #1 , #2 NL EOF");
}
#[test]
fn c23_plus_continuation_odd_indent() {
    ok("let a = 1 +\n 2\n", "let a = #1 + #2 NL EOF");
}
#[test]
fn c24_and_or_continuation() {
    ok(
        "if a and\n    b or\n  c:\n    d\n",
        "if a and b or c : NL IND d NL DED EOF",
    );
}
#[test]
fn c25_continuation_skips_blank_and_comment_lines() {
    ok("let a = 1 +\n\n# note\n  2\n", "let a = #1 + #2 NL EOF");
}
#[test]
fn c26_continuation_at_eof() {
    err("let a = 1 +", ErrorKind::UnexpectedEof);
    err("let a = 1 and\n", ErrorKind::UnexpectedEof);
}
#[test]
fn c27_colon_inside_map_at_line_end() {
    ok(
        "let m = {\"a\":\n    1}\n",
        "let m = { S[\"a\"] : #1 } NL EOF",
    );
}
#[test]
fn c28_colon_inside_parens_is_not_a_block() {
    ok(
        "items.map(fn(x): x * 2)\n",
        "items . map ( fn ( x ) : x * #2 ) NL EOF",
    );
}
#[test]
fn c29_closing_bracket_on_dedented_line() {
    ok(
        "if a:\n    f(\n1,\n2\n)\n    g\n",
        "if a : NL IND f ( #1 , #2 ) NL g NL DED EOF",
    );
}
#[test]
fn c30_unclosed_bracket() {
    err_at("let a = (1,\n 2\n", ErrorKind::UnclosedBracket, 1, 9);
}
#[test]
fn c31_mismatched_bracket() {
    err("let a = (1]\n", ErrorKind::MismatchedBracket);
}
#[test]
fn c32_extra_closer() {
    err("let a = 1)\n", ErrorKind::MismatchedBracket);
}

// ---- strings ----

#[test]
fn c33_interpolation() {
    ok(
        "let s = \"Hello {name}\"\n",
        "let s = S[\"Hello {name}\"] NL EOF",
    );
}
#[test]
fn c34_nested_quotes_in_interpolation() {
    ok(
        "let s = \"a {f(\"x\")} b\"\n",
        "let s = S[\"a {f(\"x\")} b\"] NL EOF",
    );
}
#[test]
fn c35_string_inside_string_inside_string() {
    ok(
        "\"a {\"b {\"c\"} d\"} e\"\n",
        "S[\"a {\"b {\"c\"} d\"} e\"] NL EOF",
    );
}
#[test]
fn c36_unterminated_string() {
    err("let s = \"abc\nlet t = 1\n", ErrorKind::UnterminatedString);
}
#[test]
fn c37_unterminated_triple() {
    err("let s = \"\"\"abc\n\n", ErrorKind::UnterminatedString);
}
#[test]
fn c38_triple_string_hides_layout() {
    ok(
        "if a:\n    let s = \"\"\"line1\n  weird:\n\tindent \"quoted\"\n\"\"\"\n    b\n",
        "if a : NL IND let s = S[\"\"\"line1\n  weird:\n\tindent \"quoted\"\n\"\"\"] NL b NL DED EOF",
    );
}
#[test]
fn c39_escaped_quote_and_backslash() {
    ok(
        "let s = \"a\\\"b\\\\\"\n",
        "let s = S[\"a\\\"b\\\\\"] NL EOF",
    );
}
#[test]
fn c40_escaped_brace() {
    ok("let s = \"a \\{ b\"\n", "let s = S[\"a \\{ b\"] NL EOF");
}
#[test]
fn c41_unbalanced_brace_in_string_is_an_error() {
    err("let s = \"a { b\"\n", ErrorKind::UnterminatedString);
}
#[test]
fn c42_hash_and_colon_inside_strings() {
    ok("let s = \"a # b:\"\n", "let s = S[\"a # b:\"] NL EOF");
}
#[test]
fn c43_translatable_and_bytes_literals() {
    ok(
        "Text t\"Save\"\nlet d = b\"ab\"\n",
        "Text T[t\"Save\"] NL let d = B[b\"ab\"] NL EOF",
    );
}
#[test]
fn c44_t_call_is_an_identifier() {
    ok(
        "t(\"key\", n = 1)\nt.plural(\"k\")\n",
        "t ( S[\"key\"] , n = #1 ) NL t . plural ( S[\"k\"] ) NL EOF",
    );
}
#[test]
fn c45_prefix_only_for_t_and_b() {
    ok("bx\"a\"\n", "bx S[\"a\"] NL EOF");
}
#[test]
fn c46_empty_string_and_triple_boundary() {
    ok(
        "let a = \"\"\nlet b = \"\"\"x\"\"\"\n",
        "let a = S[\"\"] NL let b = S[\"\"\"x\"\"\"] NL EOF",
    );
}
#[test]
fn c47_string_nesting_bomb_does_not_overflow() {
    let src = "\"{".repeat(5000);
    err(&src, ErrorKind::NestingTooDeep);
}
#[test]
fn c48_windows_path() {
    ok(
        "let p = \"C:\\\\a\\\\b\"\n",
        "let p = S[\"C:\\\\a\\\\b\"] NL EOF",
    );
}
#[test]
fn c49_non_ascii_in_strings_and_comments() {
    ok(
        "let s = \"ñandú 漢字 🎉\" # ¿qué?\n",
        "let s = S[\"ñandú 漢字 🎉\"] NL EOF",
    );
}
#[test]
fn c50_non_ascii_identifier_is_accepted() {
    ok(
        "let año = 1\nlet 名前 = año\n",
        "let año = #1 NL let 名前 = año NL EOF",
    );
    err("let 🎉 = 1\n", ErrorKind::InvalidChar);
}

// ---- numbers, operators ----

#[test]
fn c51_range_is_not_a_float() {
    ok(
        "for i in 0..10:\n    x\n",
        "for i in #0 .. #10 : NL IND x NL DED EOF",
    );
}
#[test]
fn c52_method_on_literal_and_float() {
    ok(
        "a = 5.seconds + 1.5.seconds\n",
        "a = #5 . seconds + #f1.5 . seconds NL EOF",
    );
}
#[test]
fn c53_digit_separators() {
    ok("1_000 + 2\n", "#1_000 + #2 NL EOF");
    err("1__0\n", ErrorKind::InvalidNumber);
    err("1_\n", ErrorKind::InvalidNumber);
}
#[test]
fn c54_number_glued_to_word() {
    err("5abc\n", ErrorKind::InvalidNumber);
}
#[test]
fn c55_operators() {
    ok(
        "a -> b == c != d <= e >= f += g -= h *= i /= j %= k\n",
        "a -> b == c != d <= e >= f += g -= h *= i /= j %= k NL EOF",
    );
}
#[test]
fn c56_optional_type_and_generics() {
    ok(
        "let x: Text? = none\nlet y: List[Int] = []\n",
        "let x : Text ? = none NL let y : List [ Int ] = [ ] NL EOF",
    );
}
#[test]
fn c57_lone_bang_and_backslash() {
    err("!a\n", ErrorKind::InvalidChar);
    err("a \\\n b\n", ErrorKind::InvalidChar);
}
#[test]
fn c58_match_range_arm() {
    ok(
        "match v:\n    1..9:\n        a\n    _:\n        b\n",
        "match v : NL IND #1 .. #9 : NL IND a NL DED _ : NL IND b NL DED DED EOF",
    );
}

// ---- words ----

#[test]
fn c59_keyword_prefixes_are_identifiers() {
    ok(
        "letter iffy fn_x selfie\n",
        "letter iffy fn_x selfie NL EOF",
    );
}
#[test]
fn c60_visibility_and_extern() {
    ok(
        "pub(pkg) fn a():\n    b\nextern rust \"x\":\n    pub fn h(d: Bytes) -> Bytes\n",
        "pub ( pkg ) fn a ( ) : NL IND b NL DED extern rust S[\"x\"] : NL IND pub fn h ( d : Bytes ) -> Bytes NL DED EOF",
    );
}
#[test]
fn c61_view_on_platforms() {
    ok(
        "view on android, ios:\n    Column:\n        Text \"x\"\n",
        "view on android , ios : NL IND Column : NL IND Text S[\"x\"] NL DED DED EOF",
    );
}
#[test]
fn c62_async_spawn_for_await() {
    ok(
        "async fn f():\n    spawn:\n        for await n in rx:\n            p = n\n",
        "async fn f ( ) : NL IND spawn : NL IND for await n in rx : NL IND p = n NL DED DED DED EOF",
    );
}

// ---- line endings, files, edges ----

#[test]
fn c63_crlf_same_as_lf() {
    let lf = "if a:\n    b\nc\n";
    let crlf = "if a:\r\n    b\r\nc\r\n";
    let a = lex(lf).unwrap_or_default();
    let b = lex(crlf).unwrap_or_default();
    assert_eq!(render(&a, lf, false), render(&b, crlf, false));
}
#[test]
fn c64_lone_cr() {
    err("a\rb\n", ErrorKind::LoneCarriageReturn);
}
#[test]
fn c65_bom() {
    ok("\u{feff}let x = 1\n", "let x = #1 NL EOF");
}
#[test]
fn c66_empty_and_blank_inputs() {
    ok("", "EOF");
    ok("\n\n", "EOF");
    ok("   \n  \n", "EOF");
    ok("# only a comment", "EOF");
    ok("   ", "EOF");
}
#[test]
fn c67_dedent_to_zero_at_eof() {
    ok(
        "a:\n    b:\n        c:\n            d",
        "a : NL IND b : NL IND c : NL IND d NL DED DED DED EOF",
    );
}
#[test]
fn c68_deep_nesting_is_iterative() {
    let mut src = String::new();
    for level in 0..200 {
        src.push_str(&" ".repeat(level * 4));
        src.push_str("if a:\n");
    }
    src.push_str(&" ".repeat(200 * 4));
    src.push_str("x\n");
    let tokens = lex(&src).unwrap_or_default();
    assert_eq!(
        tokens
            .iter()
            .filter(|t| matches!(t.kind, Kind::Indent))
            .count(),
        200
    );
}
#[test]
fn c69_one_liner_function_then_same_level() {
    ok(
        "fn f(): return 1\nfn g(): return 2\n",
        "fn f ( ) : return #1 NL fn g ( ) : return #2 NL EOF",
    );
}
#[test]
fn c70_dedent_comment_then_code() {
    ok("a:\n    b\n# back\nc\n", "a : NL IND b NL DED c NL EOF");
}
#[test]
fn c71_block_open_comment_between() {
    ok("a:\n    # first\n\n    b\n", "a : NL IND b NL DED EOF");
}
#[test]
fn c72_error_positions() {
    err_at("let x = 1\nif a:\n  b\n", ErrorKind::BadIndent, 3, 3);
    err_at("let s = \"abc\n", ErrorKind::UnterminatedString, 1, 10);
}
#[test]
fn c73_comment_at_eof_without_newline_after_block_line() {
    ok("a:\n    b # c", "a : NL IND b NL DED EOF");
}
#[test]
fn c74_continuation_comma_then_block_colon() {
    ok(
        "match a,\n b:\n    c\n",
        "match a , b : NL IND c NL DED EOF",
    );
}

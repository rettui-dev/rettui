//! Syntax highlighting for the files of a repository's copy, in the Repos
//! tab and in the web UI. syntect splits each line into scopes, and they are
//! reduced here to a few kinds, so both screens only have to know seven
//! colours.
//!
//! The text comes from a repository on the network, so nothing here may
//! panic on it, and how much is highlighted is capped in lines, in bytes per
//! line, in total bytes and in time.

use std::cell::Cell;
use std::ops::Range;
use std::sync::LazyLock;
use std::time::{Duration, Instant};

use syntect::parsing::{ParseState, Scope, ScopeStack, SyntaxReference, SyntaxSet};

/// Lines past this many stay plain.
pub const MAX_LINES: usize = 5000;
/// A line longer than this (minified code, data) stays plain, and so does
/// everything after it.
pub const MAX_LINE_BYTES: usize = 1000;
/// Text past this many bytes stays plain.
pub const MAX_BYTES: usize = 256 * 1024;
/// A file that takes longer than this to read is coloured as far as it got.
/// (Tests of other things have all the time they need: a debug build is slow
/// the first time it uses a language.)
const BUDGET: Duration = if cfg!(test) { Duration::from_secs(600) } else { Duration::from_millis(500) };

/// What a coloured piece of text is. Anything else is not listed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Comment,
    String,
    Number,
    Keyword,
    Type,
    Function,
    Constant,
}

impl Kind {
    /// The name the web UI is given.
    pub fn name(self) -> &'static str {
        match self {
            Kind::Comment => "comment",
            Kind::String => "string",
            Kind::Number => "number",
            Kind::Keyword => "keyword",
            Kind::Type => "type",
            Kind::Function => "function",
            Kind::Constant => "constant",
        }
    }
}

/// A piece of one line, as byte offsets into it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Span {
    pub range: Range<usize>,
    pub kind: Kind,
}

/// The coloured pieces of each line of a text (lines as `split('\n')`
/// cuts them). It may have fewer entries than the text has lines: the
/// rest is plain. Pieces are in order and never overlap.
pub type Spans = Vec<Vec<Span>>;

static SYNTAXES: LazyLock<SyntaxSet> = LazyLock::new(SyntaxSet::load_defaults_newlines);

/// Languages that syntect's bundled set lacks, written for rettui (see
/// `vendor/syntaxes`). None only if the bundled dump is damaged, which a test
/// rules out.
static EXTRA: LazyLock<Option<SyntaxSet>> =
    LazyLock::new(|| syntect::dumps::from_reader(&include_bytes!("../vendor/syntaxes/extra.packdump")[..]).ok());

/// What scopes mean, innermost first: the first that matches a scope of the
/// stack decides. Unlisted scopes (punctuation, variables, operators) take
/// what holds them, or stay plain.
static RULES: LazyLock<Vec<(Scope, Option<Kind>)>> = LazyLock::new(|| {
    [
        ("comment", Some(Kind::Comment)),
        ("string", Some(Kind::String)),
        ("constant.numeric", Some(Kind::Number)),
        ("constant", Some(Kind::Constant)),
        ("support.constant", Some(Kind::Constant)),
        ("keyword.operator", None),
        ("keyword", Some(Kind::Keyword)),
        ("storage", Some(Kind::Keyword)),
        ("entity.name.function", Some(Kind::Function)),
        ("support.function", Some(Kind::Function)),
        ("variable.function", Some(Kind::Function)),
        ("entity.name.tag", Some(Kind::Keyword)),
        ("markup.heading", Some(Kind::Keyword)),
        ("entity.name.section", Some(Kind::Keyword)),
        ("markup.raw", Some(Kind::String)),
        ("meta.diff", Some(Kind::Keyword)),
        ("markup.inserted", Some(Kind::String)),
        // No red among the seven: the nearest is the orange of constants.
        ("markup.deleted", Some(Kind::Constant)),
        ("entity.name", Some(Kind::Type)),
        ("support.type", Some(Kind::Type)),
        ("support.class", Some(Kind::Type)),
        ("entity.other.inherited-class", Some(Kind::Type)),
    ]
    .into_iter()
    .filter_map(|(name, kind)| Scope::new(name).ok().map(|scope| (scope, kind)))
    .collect()
});

/// A syntax, and the set it belongs to (the parser needs both).
type Found = (&'static SyntaxSet, &'static SyntaxReference);

/// The sets to look in, the extra languages first.
fn sets() -> impl Iterator<Item = &'static SyntaxSet> {
    EXTRA.as_ref().into_iter().chain(std::iter::once(&*SYNTAXES))
}

/// The syntax for a file called `path`, if it has one: by its name, by its
/// extension (a close relative's when the language is not bundled), and for a
/// script, by the `#!` line that `text` starts with.
fn syntax_for(path: &str, text: &str) -> Option<Found> {
    let name = path.rsplit('/').next().unwrap_or(path);
    let ext = name.rsplit_once('.').map(|(_, ext)| ext.to_ascii_lowercase());
    let ext = match ext.as_deref() {
        Some("mjs" | "cjs" | "jsx" | "ts" | "tsx" | "mts" | "cts") => Some("js"),
        Some("jsonc" | "json5" | "geojson") => Some("json"),
        Some("markdown" | "mkd") => Some("md"),
        Some("scss" | "less") => Some("css"),
        Some("ksh" | "dash") => Some("sh"),
        Some("plist") => Some("xml"),
        Some("ino") => Some("cpp"),
        other => other,
    };
    let by_name = match name.to_ascii_lowercase().as_str() {
        "pkgbuild" => Some("sh"),
        ".zshrc" => Some("zsh"),
        _ => None,
    };
    let first = text.lines().next().unwrap_or_default();
    sets().find_map(|set| {
        let syntax = set
            .find_syntax_by_extension(name)
            .or_else(|| by_name.and_then(|n| set.find_syntax_by_extension(n)))
            .or_else(|| ext.and_then(|e| set.find_syntax_by_extension(e)))
            // Only a script's `#!` line is looked at, and not if it is long.
            .or_else(|| if first.starts_with("#!") && first.len() <= 256 { set.find_syntax_by_first_line(first) } else { None })?;
        // Plain text has nothing to colour.
        (syntax.name != "Plain Text").then_some((set, syntax))
    })
}

/// The name of the language of a file called `path` (`text` is what it
/// holds), as the highlighter knows it.
pub fn language(path: &str, text: &str) -> Option<&'static str> {
    syntax_for(path, text).map(|(_, syntax)| syntax.name.as_str())
}

/// The kind of the innermost scope of `stack` that means something.
fn kind_of(stack: &ScopeStack) -> Option<Kind> {
    let rule = stack.as_slice().iter().rev().find_map(|scope| RULES.iter().find(|(rule, _)| rule.is_prefix_of(*scope)))?;
    rule.1
}

/// The coloured pieces of `text`, a file called `path`. Empty when the
/// language is not known, the text is too big, or reading it fails.
pub fn highlight(path: &str, text: &str) -> Spans {
    highlight_within(path, text, BUDGET)
}

/// What one response (a page with many code blocks) may spend on colouring,
/// in time and in bytes read, shared by all its blocks. Once it is spent,
/// every later block is plain.
#[derive(Debug)]
pub struct Allowance {
    deadline: Instant,
    bytes: Cell<usize>,
}

impl Allowance {
    /// A response's allowance, from now.
    pub fn new() -> Self {
        Self::with(BUDGET, MAX_BYTES)
    }

    /// An allowance of its own size.
    pub(crate) fn with(time: Duration, bytes: usize) -> Self {
        Self { deadline: Instant::now() + time, bytes: Cell::new(bytes) }
    }
}

impl Default for Allowance {
    fn default() -> Self {
        Self::new()
    }
}

/// [`highlight`], out of what is left of a response's `allowance`: the text
/// is plain if it is more than the bytes left, and is coloured as far as the
/// time left allows.
pub fn highlight_from(path: &str, text: &str, allowance: &Allowance) -> Spans {
    let left = allowance.bytes.get();
    if text.len() > left {
        return Vec::new();
    }
    allowance.bytes.set(left - text.len());
    highlight_within(path, text, allowance.deadline.saturating_duration_since(Instant::now()))
}

/// [`highlight`], giving up on the rest of the text after `budget`.
fn highlight_within(path: &str, text: &str, budget: Duration) -> Spans {
    if text.is_empty() || text.len() > MAX_BYTES {
        return Vec::new();
    }
    let Some((set, syntax)) = syntax_for(path, text) else { return Vec::new() };
    let started = Instant::now();
    let mut state = ParseState::new(syntax);
    let mut stack = ScopeStack::new();
    let mut spans: Spans = Vec::new();
    let mut line = String::new();
    for raw in text.split('\n').take(MAX_LINES) {
        if started.elapsed() > budget {
            break;
        }
        // A line too long to be worth reading can't be skipped, as the scopes
        // it opens or closes would be missed and the lines after it coloured
        // from the wrong state. So the rest of the text stays plain.
        if raw.len() > MAX_LINE_BYTES {
            break;
        }
        // The syntaxes expect each line to end with a line break.
        line.clear();
        line.push_str(raw.strip_suffix('\r').unwrap_or(raw));
        let end = line.len();
        line.push('\n');
        let Ok(ops) = state.parse_line(&line, set) else { return Vec::new() };
        let mut pieces: Vec<Span> = Vec::new();
        let mut at = 0;
        let mut kind = kind_of(&stack);
        for (to, op) in ops {
            let to = to.min(end);
            push_piece(&mut pieces, at, to, kind);
            at = at.max(to);
            if stack.apply(&op).is_err() {
                return Vec::new();
            }
            kind = kind_of(&stack);
        }
        push_piece(&mut pieces, at, end, kind);
        spans.push(pieces);
    }
    // Plain lines at the end are not worth sending.
    while spans.last().is_some_and(Vec::is_empty) {
        spans.pop();
    }
    spans
}

/// Add `from..to` as `kind`, joined to the piece before it if they touch.
fn push_piece(pieces: &mut Vec<Span>, from: usize, to: usize, kind: Option<Kind>) {
    let Some(kind) = kind else { return };
    if from >= to {
        return;
    }
    match pieces.last_mut() {
        Some(last) if last.kind == kind && last.range.end == from => last.range.end = to,
        _ => pieces.push(Span { range: from..to, kind }),
    }
}

/// `spans` for the web UI: per line, `[start, end, kind]` with offsets in
/// UTF-16 code units of the line (what `String.slice` counts).
pub fn to_json(text: &str, spans: &Spans) -> serde_json::Value {
    let lines: Vec<serde_json::Value> = text
        .split('\n')
        .zip(spans)
        .map(|(line, pieces)| {
            // Offsets in UTF-16 units at each byte boundary the pieces use.
            let units = |byte: usize| line.get(..byte).map_or(0, |head| head.encode_utf16().count());
            pieces.iter().map(|p| serde_json::json!([units(p.range.start), units(p.range.end), p.kind.name()])).collect()
        })
        .collect();
    serde_json::Value::Array(lines)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `highlight`, with all the time it needs: the first use of a language
    /// compiles its rules, which a debug build does slowly.
    fn hl(path: &str, text: &str) -> Spans {
        highlight_within(path, text, Duration::from_secs(600))
    }

    /// What `highlight` finds, as (kind, text) pairs of the first line with any.
    fn found(path: &str, text: &str) -> Vec<(Kind, String)> {
        let lines: Vec<&str> = text.split('\n').collect();
        hl(path, text)
            .iter()
            .enumerate()
            .flat_map(|(i, pieces)| pieces.iter().map(move |p| (i, p)))
            .map(|(i, p)| (p.kind, lines[i][p.range.clone()].to_string()))
            .collect()
    }

    fn has(found: &[(Kind, String)], kind: Kind, text: &str) -> bool {
        found.iter().any(|(k, t)| *k == kind && t == text)
    }

    #[test]
    fn rust_has_keywords_strings_numbers_and_comments() {
        let got = found("src/main.rs", "fn main() {\n    let x = 42; // answer\n    println!(\"hi\");\n}\n");
        assert!(has(&got, Kind::Keyword, "fn"), "{got:?}");
        assert!(has(&got, Kind::Function, "main"), "{got:?}");
        assert!(has(&got, Kind::Number, "42"), "{got:?}");
        assert!(got.iter().any(|(k, t)| *k == Kind::Comment && t.contains("answer")), "{got:?}");
        assert!(got.iter().any(|(k, t)| *k == Kind::String && t.contains("hi")), "{got:?}");
    }

    #[test]
    fn python_javascript_and_json_are_read() {
        let py = found("a.py", "def f(x):\n    return 'a' + \"\"\"b\nc\"\"\"  # n\n");
        assert!(has(&py, Kind::Keyword, "def") && has(&py, Kind::Keyword, "return"), "{py:?}");
        // A string that goes on to the next line is coloured there too.
        assert!(py.iter().any(|(k, t)| *k == Kind::String && t.starts_with("c")), "{py:?}");
        let js = found("a.js", "const n = 3;\nfunction go() { return null }\n");
        assert!(has(&js, Kind::Number, "3") && has(&js, Kind::Keyword, "function"), "{js:?}");
        let ts = found("a.ts", "const n = 3;\n");
        assert!(has(&ts, Kind::Number, "3"), "{ts:?}");
        let json = found("a.json", "{\"k\": [1, true, \"v\"]}\n");
        assert!(has(&json, Kind::Number, "1") && has(&json, Kind::Constant, "true"), "{json:?}");
    }

    #[test]
    fn markdown_headings_are_coloured() {
        let md = found("README.md", "# Title\n\ntext `code`\n");
        assert!(md.iter().any(|(k, t)| *k == Kind::Keyword && t.contains("Title")), "{md:?}");
        assert!(md.iter().any(|(k, _)| *k == Kind::String), "{md:?}");
    }

    #[test]
    fn unknown_files_empty_text_and_plain_text_stay_plain() {
        assert!(hl("a.unknownext", "fn main() {}").is_empty());
        assert!(hl("noextension", "fn main() {}").is_empty());
        assert!(hl("a.txt", "fn main() {}").is_empty());
        assert!(hl("a.rs", "").is_empty());
        assert!(hl("", "x").is_empty());
        assert!(hl("dir.rs/", "fn x() {}").is_empty());
        // Nothing to colour in a text of plain words.
        assert!(hl("a.rs", "\n\n\n").is_empty());
    }

    #[test]
    fn a_file_is_known_by_its_whole_name_too() {
        assert!(has(&found("sub/Makefile", "# note\nall: x\n"), Kind::Comment, "# note"));
        assert!(!hl("a.RS", "fn main() {}\n").is_empty());
    }

    #[test]
    fn limits_hold() {
        let long = format!("let s = \"{}\";\nlet n = 1;\n", "x".repeat(MAX_LINE_BYTES * 2));
        let spans = hl("a.rs", &long);
        assert!(spans.is_empty(), "the long line and what follows it are left plain");
        let after = format!("let a = 1;\nlet s = \"{}\";\nlet n = 1;\n", "x".repeat(MAX_LINE_BYTES * 2));
        let spans = hl("a.rs", &after);
        assert_eq!(spans.len(), 1, "lines before the long one are read, nothing after");
        assert!(spans[0].iter().any(|p| p.kind == Kind::Number));
        let big = "let a = 1;\n".repeat(MAX_BYTES / 10 + 1);
        assert!(hl("a.rs", &big).is_empty());
        // No matter how long it takes (a debug build is slow).
        let many = "let a = 1;\n".repeat(MAX_LINES + 100);
        assert_eq!(hl("a.rs", &many).len(), MAX_LINES);
        // A file that takes too long is coloured as far as it got.
        assert!(highlight_within("a.rs", &many, Duration::ZERO).len() < MAX_LINES);
    }

    #[test]
    fn a_long_line_does_not_leave_later_lines_coloured_from_stale_state() {
        // The comment closes on the long line, which is not read: the code after
        // it must not be taken for part of the comment.
        let text = format!("/*\n{}*/\nfun main() {{}}\n", "x".repeat(MAX_LINE_BYTES + 1));
        let spans = hl("a.kt", &text);
        assert!(spans.len() <= 2, "no spans for the line after the long one");
        assert!(spans.get(2).is_none_or(Vec::is_empty));
    }

    #[test]
    fn a_response_has_one_allowance_for_all_its_blocks() {
        let text = "let a = 1;\n";
        // Time spent: plain, as when the highlighter has nothing to say.
        assert!(highlight_from("a.rs", text, &Allowance::with(Duration::ZERO, MAX_BYTES)).is_empty());
        // Time left: coloured, and the bytes are used up block by block.
        let allowance = Allowance::with(Duration::from_secs(600), text.len() * 2);
        assert!(!highlight_from("a.rs", text, &allowance).is_empty());
        assert!(!highlight_from("a.rs", text, &allowance).is_empty());
        assert!(highlight_from("a.rs", text, &allowance).is_empty(), "past the bytes");
        assert!(highlight_from("a.rs", "", &allowance).is_empty());
    }

    #[test]
    fn odd_text_never_panics() {
        for text in ["\r\n\r\n", "\0\u{1}\u{7f}", "\"unterminated", "/* open", "fn \u{1F600}", "((((((((((", "\\", "'''"] {
            for path in [
                "a.rs",
                "a.py",
                "a.js",
                "a.json",
                "a.md",
                "a.html",
                "a.sh",
                "a.c",
                "a.yml",
                "a.xml",
                "a.toml",
                "a.ini",
                "Dockerfile",
                "a.kt",
                "a.swift",
                "a.zig",
                "a.sql",
                "a.css",
                "a.diff",
                "a.go",
                "a.java",
                "a.cs",
                "a.lua",
                "a.rb",
                "Makefile",
            ] {
                let spans = hl(path, text);
                let lines: Vec<&str> = text.split('\n').collect();
                for (i, pieces) in spans.iter().enumerate() {
                    let mut end = 0;
                    for p in pieces {
                        assert!(p.range.start >= end && p.range.start < p.range.end, "{path} {text:?}");
                        assert!(lines[i].get(p.range.clone()).is_some(), "{path} {text:?}: {p:?}");
                        end = p.range.end;
                    }
                }
            }
        }
    }

    #[test]
    fn carriage_returns_are_not_coloured() {
        let spans = hl("a.rs", "let a = 1; // x\r\nlet b = 2;\r\n");
        assert_eq!(spans[0].last().map(|p| p.range.end), Some("let a = 1; // x".len()));
    }

    #[test]
    fn json_offsets_count_utf16_units() {
        // The emoji is two UTF-16 units and four bytes.
        let text = "let s = \"\u{1F600}é\"; let n = 5;\n";
        let spans = hl("a.rs", text);
        let json = to_json(text, &spans);
        let line = json[0].as_array().expect("a list of pieces");
        let units: Vec<u16> = text.split('\n').next().unwrap().encode_utf16().collect();
        let slice = |a: u64, b: u64| String::from_utf16(&units[a as usize..b as usize]).unwrap();
        let string = line.iter().find(|p| p[2] == "string").expect("a string");
        assert_eq!(slice(string[0].as_u64().unwrap(), string[1].as_u64().unwrap()), "\"\u{1F600}é\"");
        let number = line.iter().find(|p| p[2] == "number").expect("a number");
        assert_eq!(slice(number[0].as_u64().unwrap(), number[1].as_u64().unwrap()), "5");
    }

    #[test]
    fn json_is_a_list_per_line() {
        assert_eq!(to_json("a\nb", &Vec::new()), serde_json::json!([]));
        let text = "let a;\n\nlet b;\n";
        let json = to_json(text, &hl("a.rs", text));
        assert_eq!(json[0][0], serde_json::json!([0, 3, "keyword"]));
        assert_eq!(json[1], serde_json::json!([]));
        assert_eq!(json[2][0], serde_json::json!([0, 3, "keyword"]));
    }

    #[test]
    fn the_bundled_extra_languages_load() {
        assert!(EXTRA.as_ref().is_some_and(|set| set.syntaxes().len() >= 6));
    }

    #[test]
    fn languages_are_found_by_name_extension_and_first_line() {
        let name = |path: &str, text: &str| language(path, text);
        assert_eq!(name("src/main.rs", ""), Some("Rust"));
        assert_eq!(name("a/b/Makefile", ""), Some("Makefile"));
        assert_eq!(name("Dockerfile", ""), Some("Dockerfile"));
        assert_eq!(name("ci/build.dockerfile", ""), Some("Dockerfile"));
        assert_eq!(name("Containerfile", ""), Some("Dockerfile"));
        assert_eq!(name("x.PY", ""), Some("Python"));
        assert_eq!(name("Cargo.lock", ""), Some("TOML"));
        assert_eq!(name("a.toml", ""), Some("TOML"));
        assert_eq!(name("a.service", ""), Some("INI"));
        assert_eq!(name("a.kts", ""), Some("Kotlin"));
        assert_eq!(name("a.swift", ""), Some("Swift"));
        assert_eq!(name("a.zig", ""), Some("Zig"));
        assert_eq!(name("a.scss", ""), Some("CSS"));
        assert_eq!(name("PKGBUILD", ""), Some("Bourne Again Shell (bash)"));
        assert_eq!(name("a.mjs", ""), Some("JavaScript"));
        assert_eq!(name("bin/tool", "#!/usr/bin/env python3\nx = 1"), Some("Python"));
        assert_eq!(name("run", "#!/bin/bash -e\nls"), Some("Bourne Again Shell (bash)"));
        assert_eq!(name("run", "#!/usr/bin/env swift\nlet x = 1"), Some("Swift"));
        // A first line only counts as a script's when it starts `#!`, and is short.
        assert_eq!(name("run", "python3\nx"), None);
        assert_eq!(name("run", &format!("#!/bin/bash {}\n", "x".repeat(300))), None);
        assert_eq!(name("notes.txt", ""), None);
        assert_eq!(name("noext", "#!"), None);
        assert_eq!(name("", ""), None);
    }

    #[test]
    fn languages_the_set_lacks_are_coloured() {
        let toml = found("a.toml", "[package]\nname = \"rettui\" # it\nn = 0x1F\non = true\nd = 1979-05-27\n");
        assert!(has(&toml, Kind::Keyword, "package"), "{toml:?}");
        assert!(has(&toml, Kind::Keyword, "name"), "{toml:?}");
        assert!(has(&toml, Kind::String, "\"rettui\"") && has(&toml, Kind::Comment, "# it"), "{toml:?}");
        assert!(
            has(&toml, Kind::Number, "0x1F") && has(&toml, Kind::Constant, "true") && has(&toml, Kind::Number, "1979-05-27"),
            "{toml:?}"
        );
        let multi = found("a.toml", "s = \"\"\"a\nb\"\"\"\nt = \'\'\'x\'\'\'\n");
        assert!(multi.iter().any(|(k, t)| *k == Kind::String && t.starts_with('b')), "{multi:?}");
        let ini = found("a.ini", "; c\n[main]\nkey = \"v\"\nn = 5\nflag = yes\n");
        assert!(has(&ini, Kind::Comment, "; c") && has(&ini, Kind::Keyword, "main") && has(&ini, Kind::Keyword, "key"), "{ini:?}");
        assert!(has(&ini, Kind::String, "\"v\"") && has(&ini, Kind::Number, "5") && has(&ini, Kind::Constant, "yes"), "{ini:?}");
        let docker = found("Dockerfile", "# base\nFROM rust AS build\nENV A=\"b\" C=$D\n");
        assert!(
            has(&docker, Kind::Comment, "# base") && has(&docker, Kind::Keyword, "FROM") && has(&docker, Kind::Keyword, "AS"),
            "{docker:?}"
        );
        assert!(has(&docker, Kind::Keyword, "ENV") && has(&docker, Kind::String, "\"b\""), "{docker:?}");
        let kotlin = found("a.kt", "/* c */\nfun main() {\n  val s = \"x\"\n  println(1)\n}\n@Test class A\n");
        assert!(
            has(&kotlin, Kind::Keyword, "fun") && has(&kotlin, Kind::Function, "main") && has(&kotlin, Kind::Keyword, "val"),
            "{kotlin:?}"
        );
        assert!(
            has(&kotlin, Kind::String, "\"x\"") && has(&kotlin, Kind::Function, "println") && has(&kotlin, Kind::Number, "1"),
            "{kotlin:?}"
        );
        assert!(
            has(&kotlin, Kind::Keyword, "@Test") && has(&kotlin, Kind::Type, "A") && has(&kotlin, Kind::Comment, "/* c */"),
            "{kotlin:?}"
        );
        let swift = found("a.swift", "// c\nfunc go(_ x: Int) -> Bool {\n  let s = \"a\\(x)\"\n  return nil == 2\n}\n");
        assert!(has(&swift, Kind::Keyword, "func") && has(&swift, Kind::Function, "go") && has(&swift, Kind::Type, "Int"), "{swift:?}");
        assert!(has(&swift, Kind::Constant, "nil") && has(&swift, Kind::Number, "2") && has(&swift, Kind::Comment, "// c"), "{swift:?}");
        let zig = found("a.zig", "const std = @import(\"std\");\npub fn main() !void {\n  var x: u32 = 0b1;\n}\n// c\n");
        assert!(has(&zig, Kind::Keyword, "const") && has(&zig, Kind::Keyword, "pub") && has(&zig, Kind::Function, "main"), "{zig:?}");
        assert!(has(&zig, Kind::Function, "@import") && has(&zig, Kind::String, "\"std\"") && has(&zig, Kind::Type, "u32"), "{zig:?}");
        assert!(has(&zig, Kind::Number, "0b1") && has(&zig, Kind::Comment, "// c"), "{zig:?}");
    }

    #[test]
    fn other_bundled_languages_are_coloured() {
        let yaml = found("a.yml", "on:\n  push: true\n");
        assert!(has(&yaml, Kind::Keyword, "push") && has(&yaml, Kind::Constant, "true"), "{yaml:?}");
        let c = found("a.c", "/* one\ntwo */ int x;\n#include <stdio.h>\n");
        assert!(c.iter().any(|(k, t)| *k == Kind::Comment && t.starts_with("two")), "{c:?}");
        assert!(has(&found("a.sql", "SELECT * FROM t WHERE a = 'x'"), Kind::Keyword, "WHERE"));
        assert!(has(&found("a.sh", "# c\necho \"$HOME\"\n"), Kind::Comment, "# c"));
        assert!(has(&found("a.html", "<!-- c -->\n<a href=\"x\">y</a>"), Kind::Comment, "<!-- c -->"));
        assert!(has(&found("a.css", "a { color: red; } /* c */"), Kind::Comment, "/* c */"));
        assert!(has(&found("a.lua", "--[[ x ]] local y = nil"), Kind::Comment, "--[[ x ]]"));
        assert!(has(&found("a.go", "func main() {}\n"), Kind::Keyword, "func"));
        assert!(has(&found("a.java", "public class A {}\n"), Kind::Keyword, "class"));
        assert!(has(&found("a.rb", "def f; end # c\n"), Kind::Comment, "# c"));
        assert!(has(&found("a.cs", "class A { int x = 1; }\n"), Kind::Keyword, "class"));
        let diff = found("a.diff", "--- a\n+++ b\n@@ -1 +1 @@\n-old\n+new\n same\n");
        assert!(has(&diff, Kind::Keyword, "@@ -1 +1 @@") && has(&diff, Kind::Keyword, "--- a"), "{diff:?}");
        assert!(has(&diff, Kind::Constant, "-old") && has(&diff, Kind::String, "+new"), "{diff:?}");
        assert!(!diff.iter().any(|(_, t)| t.contains("same")), "{diff:?}");
    }

    #[test]
    fn a_long_line_takes_one_pass() {
        let line = "${a &b [c] key: 'd $x <e f=\"".repeat(20_000);
        let started = Instant::now();
        for path in ["a.sh", "a.html", "a.yml", "a.toml", "a.rs", "a.c", "Makefile", "a.ini", "a.kt"] {
            assert!(hl(path, &line).iter().all(Vec::is_empty), "{path}");
        }
        // Many short ones are fine, too.
        let many = "${a &b [c] key: 'd $x <e f=\"\n".repeat(2000);
        for path in ["a.sh", "a.html", "a.yml", "a.toml", "a.rs", "a.c", "Makefile", "a.ini", "a.kt"] {
            let _ = hl(path, &many);
        }
        assert!(started.elapsed() < Duration::from_secs(60), "{:?}", started.elapsed());
    }
}

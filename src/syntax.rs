//! Syntax highlighting for the files of a repository's copy, in the Repos
//! tab and in the web UI. syntect splits each line into scopes, and they are
//! reduced here to a few kinds, so both screens only have to know seven
//! colours.
//!
//! The text comes from a repository on the network, so nothing here may
//! panic on it, and how much is highlighted is capped in lines, in bytes per
//! line, in total bytes and in time.

use std::ops::Range;
use std::sync::LazyLock;
use std::time::{Duration, Instant};

use syntect::parsing::{ParseState, Scope, ScopeStack, SyntaxReference, SyntaxSet};

/// Lines past this many stay plain.
pub const MAX_LINES: usize = 5000;
/// A line longer than this (minified code, data) stays plain.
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
        ("entity.name", Some(Kind::Type)),
        ("support.type", Some(Kind::Type)),
        ("support.class", Some(Kind::Type)),
        ("entity.other.inherited-class", Some(Kind::Type)),
    ]
    .into_iter()
    .filter_map(|(name, kind)| Scope::new(name).ok().map(|scope| (scope, kind)))
    .collect()
});

/// The syntax for a file called `path`, if it has one. Extensions of
/// languages that the bundled syntaxes lack are read as a close relative.
fn syntax_for(path: &str) -> Option<&'static SyntaxReference> {
    let name = path.rsplit('/').next().unwrap_or(path);
    let set: &'static SyntaxSet = &SYNTAXES;
    let found = set.find_syntax_by_extension(name).or_else(|| {
        let (_, ext) = name.rsplit_once('.')?;
        let ext = ext.to_ascii_lowercase();
        let ext = match ext.as_str() {
            "mjs" | "cjs" | "jsx" | "ts" | "tsx" | "mts" | "cts" => "js",
            "jsonc" | "json5" | "geojson" => "json",
            "markdown" | "mkd" => "md",
            "yaml" => "yml",
            other => other,
        };
        set.find_syntax_by_extension(ext)
    })?;
    // Plain text has nothing to colour.
    (found.name != "Plain Text").then_some(found)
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

/// [`highlight`], giving up on the rest of the text after `budget`.
fn highlight_within(path: &str, text: &str, budget: Duration) -> Spans {
    if text.is_empty() || text.len() > MAX_BYTES {
        return Vec::new();
    }
    let Some(syntax) = syntax_for(path) else { return Vec::new() };
    let started = Instant::now();
    let mut state = ParseState::new(syntax);
    let mut stack = ScopeStack::new();
    let mut spans: Spans = Vec::new();
    let mut line = String::new();
    for raw in text.split('\n').take(MAX_LINES) {
        if started.elapsed() > budget {
            break;
        }
        // A line too long to be worth reading is left alone, as are the
        // scopes it would open.
        if raw.len() > MAX_LINE_BYTES {
            spans.push(Vec::new());
            continue;
        }
        // The syntaxes expect each line to end with a line break.
        line.clear();
        line.push_str(raw.strip_suffix('\r').unwrap_or(raw));
        let end = line.len();
        line.push('\n');
        let Ok(ops) = state.parse_line(&line, &SYNTAXES) else { return Vec::new() };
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
        assert!(spans[0].is_empty(), "the long line is left plain");
        assert!(spans[1].iter().any(|p| p.kind == Kind::Number), "the next one is read");
        let big = "let a = 1;\n".repeat(MAX_BYTES / 10 + 1);
        assert!(hl("a.rs", &big).is_empty());
        // No matter how long it takes (a debug build is slow).
        let many = "let a = 1;\n".repeat(MAX_LINES + 100);
        assert_eq!(hl("a.rs", &many).len(), MAX_LINES);
        // A file that takes too long is coloured as far as it got.
        assert!(highlight_within("a.rs", &many, Duration::ZERO).len() < MAX_LINES);
    }

    #[test]
    fn odd_text_never_panics() {
        for text in ["\r\n\r\n", "\0\u{1}\u{7f}", "\"unterminated", "/* open", "fn \u{1F600}", "((((((((((", "\\", "'''"] {
            for path in ["a.rs", "a.py", "a.js", "a.json", "a.md", "a.html", "a.sh", "a.c", "a.yml", "a.xml"] {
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
}

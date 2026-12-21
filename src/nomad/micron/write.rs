//! Writing Micron: text escaped so it shows as written, links, and source
//! code coloured by [`crate::syntax`], for the pages rettui makes itself.

use crate::syntax::{self, Kind};

/// Text as Micron shows it literally: its backslashes and backticks escaped,
/// tabs as spaces and control characters as visible symbols.
pub fn escape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            '\\' | '`' => {
                out.push('\\');
                out.push(c);
            }
            '\t' => out.push_str("    "),
            c => out.push(super::source::visible(c)),
        }
    }
    out
}

/// A whole line of text, escaped, including what would mean something at
/// the start of a line (headings, comments, dividers, section ends).
pub fn line(text: &str) -> String {
    let escaped = escape(text);
    if escaped.starts_with(['#', '>', '<', '-']) { format!("\\{escaped}") } else { escaped }
}

/// A link label: Micron ends one at a backtick or `]`.
fn label(text: &str) -> String {
    escape(&text.replace(['`', ']'], "'"))
}

/// Whether a link variable's value can go in a link as it is: a link's
/// fields end at `]` and split at `|`, `` ` `` and `=`, and are trimmed.
fn plain_value(value: &str) -> bool {
    value.trim() == value && !value.contains(['`', '|', ']', '=', '\\']) && !value.chars().any(char::is_control)
}

/// A link to `path` (`:/page/x.mu`, or another node's) with page variables.
/// A value a link can't carry as it is goes as hex, in `<key>_x`, which
/// [`var`] reads back.
pub fn link(text: &str, path: &str, vars: &[(&str, &str)]) -> String {
    let mut out = format!("`[{}`{path}", label(text));
    for (i, (key, value)) in vars.iter().enumerate() {
        out.push(if i == 0 { '`' } else { '|' });
        if plain_value(value) {
            out.push_str(&format!("{key}={value}"));
        } else {
            out.push_str(&format!("{key}_x={}", hex::encode(value)));
        }
    }
    out.push(']');
    out
}

/// A page variable from a request: `var_<key>`, or its hex form from [`link`].
pub fn var<'a>(vars: &'a std::collections::BTreeMap<String, String>, key: &str) -> Option<std::borrow::Cow<'a, str>> {
    if let Some(value) = vars.get(&format!("var_{key}")) {
        return Some(value.as_str().into());
    }
    let bytes = hex::decode(vars.get(&format!("var_{key}_x"))?).ok()?;
    String::from_utf8(bytes).ok().map(Into::into)
}

/// What the page source view's tokenizer finds in Micron, which syntect has
/// no syntax for, so its tokens are mapped on to the same colours.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Token {
    Plain,
    Code(Kind),
    /// Micron's directives and tags.
    Meta,
}

/// The colour a kind of source is shown in (Micron's three hex digits), and
/// whether it's italic.
fn colour(token: Token) -> Option<(&'static str, bool)> {
    Some(match token {
        Token::Plain => return None,
        Token::Code(Kind::Keyword) => ("c8f", false),
        Token::Code(Kind::Type) => ("fc6", false),
        Token::Code(Kind::Constant | Kind::Number) => ("f96", false),
        Token::Code(Kind::String) => ("9d7", false),
        Token::Code(Kind::Comment) => ("888", true),
        Token::Code(Kind::Function) => ("7bf", false),
        Token::Meta => ("e87", false),
    })
}

/// `text` in a kind's colour.
fn coloured(token: Token, text: &str) -> String {
    match colour(token) {
        Some((rgb, true)) => format!("`F{rgb}`*{}`*`f", escape(text)),
        Some((rgb, false)) => format!("`F{rgb}{}`f", escape(text)),
        None => escape(text),
    }
}

/// Whether a file called `path` is Micron, which keeps the page source
/// view's own tokenizer: it colours the markup as the markup works.
fn is_micron(path: &str) -> bool {
    path.rsplit_once('.').is_some_and(|(_, ext)| ext.eq_ignore_ascii_case("mu"))
}

/// The name of the language of a file called `path` holding `text`.
pub fn language(path: &str, text: &str) -> Option<&'static str> {
    if is_micron(path) { Some("Micron") } else { syntax::language(path, text) }
}

/// Micron's own source, coloured as the page source view colours it.
fn micron_lines(text: &str) -> Vec<String> {
    use super::source::Token as M;
    super::source::tokenize(text)
        .into_iter()
        .map(|tokens| {
            tokens
                .into_iter()
                .map(|(token, text)| {
                    let token = match token {
                        M::Text => Token::Plain,
                        M::Comment => Token::Code(Kind::Comment),
                        M::Directive | M::Tag => Token::Meta,
                        M::Structure => Token::Code(Kind::Keyword),
                        M::Link => Token::Code(Kind::Function),
                        M::Field => Token::Code(Kind::Type),
                        M::Image | M::Escape => Token::Code(Kind::Constant),
                        M::Literal => Token::Code(Kind::String),
                    };
                    coloured(token, &text)
                })
                .collect()
        })
        .collect()
}

/// Source code as Micron lines, coloured for the file called `path` (as plain
/// text when that is `None`, or the language is not known). Each line is
/// escaped, but not for the start of a line: put something before it, or use
/// [`line`]'s escaping, as needed. The colouring comes out of the response's
/// `allowance`; when it is spent the text is plain.
pub fn code(path: Option<&str>, text: &str, allowance: &syntax::Allowance) -> Vec<String> {
    let lines: Vec<&str> = text.split('\n').collect();
    let plain = |line: &str| escape(line.strip_suffix('\r').unwrap_or(line));
    let Some(path) = path else { return lines.into_iter().map(plain).collect() };
    if is_micron(path) {
        return micron_lines(text);
    }
    let mut spans = syntax::highlight_from(path, text, allowance).into_iter();
    lines
        .into_iter()
        .map(|line| {
            // Lines past the last coloured one have no spans.
            let spans = spans.next().unwrap_or_default();
            let line = line.strip_suffix('\r').unwrap_or(line);
            let mut out = String::new();
            let mut at = 0;
            for span in spans {
                // Ranges come in order and inside their line.
                let (Some(before), Some(piece)) = (line.get(at..span.range.start), line.get(span.range.clone())) else { continue };
                out.push_str(&escape(before));
                out.push_str(&coloured(Token::Code(span.kind), piece));
                at = span.range.end;
            }
            out.push_str(&escape(line.get(at..).unwrap_or_default()));
            out
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use super::*;
    use crate::nomad::micron;
    use crate::syntax::Allowance;

    /// What a line of Micron shows.
    fn shown(source: &str) -> String {
        let page = micron::parse(source);
        page.lines
            .iter()
            .filter_map(|line| match line {
                micron::MLine::Text { spans, .. } => Some(spans.iter().map(|s| s.text.as_str()).collect::<String>()),
                _ => None,
            })
            .collect::<Vec<_>>()
            .join("\n")
    }

    #[test]
    fn escaped_text_shows_as_written() {
        for text in ["a `!bold`! b", "back\\slash `` end", "# not a comment", "> not a heading", "- not a rule", "<not reset", "`="] {
            assert_eq!(shown(&line(text)), text, "{text}");
        }
        assert_eq!(escape("a\tb\u{1b}[2J"), "a    b\u{241b}[2J");
    }

    #[test]
    fn links_carry_values_they_cannot_hold_as_hex() {
        let made = link("a]b`c", ":/page/blob.mu", &[("g", "public"), ("path", "dir/we|ird]=name ")]);
        assert!(made.starts_with("`[a'b'c`:/page/blob.mu`g=public|path_x="), "{made}");
        let page = micron::parse(&made);
        let fields: BTreeMap<String, String> = page
            .items
            .iter()
            .find_map(|item| match item {
                micron::Interactive::Link { url, fields, .. } => {
                    assert_eq!(url, ":/page/blob.mu");
                    Some(page.request_fields(fields))
                }
                _ => None,
            })
            .unwrap();
        assert_eq!(var(&fields, "g").as_deref(), Some("public"));
        assert_eq!(var(&fields, "path").as_deref(), Some("dir/we|ird]=name "));
        assert_eq!(var(&fields, "nope"), None);
        let bad = BTreeMap::from([("var_p_x".to_string(), "zz".to_string())]);
        assert_eq!(var(&bad, "p"), None);
    }

    #[test]
    fn code_is_coloured_and_still_reads_the_same() {
        let lines = code(Some("main.rs"), "fn main() { let s = \"`x`\\\\\"; } // hi\r\n\tok", &Allowance::new());
        assert!(lines[0].contains("`Fc8ffn`f") && lines[0].contains("`F888`*// hi`*`f"), "{}", lines[0]);
        assert_eq!(shown(&lines[0]), "fn main() { let s = \"`x`\\\\\"; } // hi");
        assert_eq!(shown(&lines[1]), "    ok");
        assert_eq!(code(None, "plain `text`", &Allowance::new()), ["plain \\`text\\`"]);
        let mu = code(Some("index.mu"), ">Title\n`!bold`!", &Allowance::new());
        assert!(mu[0].starts_with("`Fc8f>") && mu[1].contains("`Fe87"), "{mu:?}");
        assert_eq!(shown(&format!(" {}", mu[1])), " `!bold`!");
    }

    #[test]
    fn code_is_plain_once_the_allowance_is_spent() {
        let text = "fn main() { let s = \"`x`\"; } // hi\r\n\tok";
        let spent = Allowance::with(std::time::Duration::ZERO, crate::syntax::MAX_BYTES);
        let plain = code(None, text, &spent);
        assert_eq!(code(Some("main.rs"), text, &spent), plain);
        assert_ne!(code(Some("main.rs"), text, &Allowance::new()), plain, "it is coloured with time to spare");
        // One response's blocks share it: when the bytes are gone, the later ones are plain.
        let few = Allowance::with(std::time::Duration::from_secs(600), text.len());
        assert_ne!(code(Some("main.rs"), text, &few), plain);
        assert_eq!(code(Some("main.rs"), text, &few), plain);
    }

    #[test]
    fn languages_are_named_and_micron_keeps_its_own() {
        assert_eq!(language("pages/index.mu", ""), Some("Micron"));
        assert_eq!(language("INDEX.MU", ""), Some("Micron"));
        assert_eq!(language("a.rs", ""), Some("Rust"));
        assert_eq!(language("run", "#!/usr/bin/env python3\n"), Some("Python"));
        assert_eq!(language("notes.txt", ""), None);
        assert_eq!(language("mu", ""), None);
        // Micron is not read as code: its markup is coloured as the page source view does.
        let mu = code(Some("a.MU"), "# a comment\n>Heading\n`[link`:/page/x.mu]", &Allowance::new());
        assert!(mu[0].starts_with("`F888`*"), "{mu:?}");
        assert!(mu[1].starts_with("`Fc8f>"), "{mu:?}");
        assert!(mu[2].contains("`F7bf"), "{mu:?}");
    }

    #[test]
    fn code_of_any_language_reads_the_same_as_written() {
        for (path, text) in [
            ("a.toml", "[a]\nk = \"v\" # c\n"),
            ("Dockerfile", "FROM x AS y\r\nRUN echo `ls`\n"),
            ("a.kt", "fun f() = \"\"\"a\n`b\\\"\"\"\n"),
            ("a.py", "x = '''a\n\tb'''\n\n\n"),
            ("a.rs", "// \u{1F600} é\nlet s = \"é\";"),
            ("a.unknown", "plain `text` \\"),
        ] {
            let lines = code(Some(path), text, &Allowance::new());
            let expected: Vec<String> = text.split('\n').map(|l| l.strip_suffix('\r').unwrap_or(l).replace('\t', "    ")).collect();
            assert_eq!(lines.len(), expected.len(), "{path}");
            for (made, want) in lines.iter().zip(&expected) {
                assert_eq!(&shown(&format!(" {made}"))[1..], want, "{path}: {made}");
            }
        }
        // Past the lines the highlighter reads, a text is plain.
        let long = "a\n".repeat(crate::syntax::MAX_LINES + 5);
        let lines = code(Some("a.rs"), &long, &Allowance::new());
        assert_eq!(lines.len(), crate::syntax::MAX_LINES + 6);
        assert_eq!(lines.last().map(String::as_str), Some(""));
    }
}

//! Edge assertions supported by the XML importer. The consuming pattern
//! and its guards use finite automata; no recursive regex evaluator.
use regex::{Captures, Regex, RegexBuilder};

fn closing(source: &str) -> Option<usize> {
    let mut depth = 1;
    let (mut escaped, mut class) = (false, false);
    for (i, c) in source.char_indices() {
        if escaped {
            escaped = false;
            continue;
        }
        match c {
            '\\' => escaped = true,
            '[' => class = true,
            ']' => class = false,
            '(' if !class => depth += 1,
            ')' if !class => depth -= 1,
            _ => {}
        }
        if depth == 0 {
            return Some(i);
        }
    }
    None
}

pub(super) fn normalize(source: &str) -> String {
    // In Java, escaping non-ASCII punctuation is legal. Preserve escaped
    // backslashes and Unicode classes instead of discarding unknown escapes.
    let mut out = String::with_capacity(source.len());
    let mut it = source.chars().peekable();
    while let Some(c) = it.next() {
        if c == '\\' {
            if let Some(&next) = it.peek() {
                if next == '\\' {
                    out.push(c);
                    out.push(it.next().unwrap());
                    continue;
                }
                if !next.is_ascii() && !next.is_alphanumeric() {
                    continue;
                }
            }
        }
        out.push(c)
    }
    out.replace(r"\p{Punct}", r"\p{P}")
        .replace(r"\p{Digit}", r"\p{Nd}")
}

// Inside a negative prefix guard, an end-of-guard assertion excluding
// single-character alternatives can consume that character (or EOF).
pub(super) fn expand_tail(source: &str) -> String {
    if let Some((prefix, chars)) = source
        .strip_suffix("))")
        .and_then(|s| s.rsplit_once("(?!("))
    {
        if chars
            .split('|')
            .all(|c| c.len() == 1 && c.as_bytes()[0].is_ascii_alphanumeric())
        {
            return format!(r"{prefix}(?:[^{}]|\z)", chars.replace('|', ""));
        }
    }
    source.to_string()
}

struct Guard {
    regex: Regex,
    before: bool,
    leading: bool,
    positive: bool,
}

pub(super) struct ContextRegex {
    body: Regex,
    guards: Vec<Guard>,
}

impl ContextRegex {
    pub(super) fn compile(source: &str, sensitive: bool) -> Option<Self> {
        let build = |s: &str| {
            RegexBuilder::new(s)
                .case_insensitive(!sensitive)
                .size_limit(4 * 1024 * 1024)
                .dfa_size_limit(16384)
                .build()
                .ok()
        };
        // Java (?U) means Unicode character classes, the Rust default;
        // in Rust the same spelling would instead invert greediness.
        let source = normalize(source.strip_prefix("(?U)").unwrap_or(source));
        if let Some(body) = build(&source) {
            return Some(Self {
                body,
                guards: vec![],
            });
        }
        let mut guards = vec![];
        let mut body = String::new();
        let mut rest = source.as_str();
        let mut leading = true;
        while let Some((start, kind, before, positive)) = [
            ("(?<!", true, false),
            ("(?<=", true, true),
            ("(?!", false, false),
            ("(?=", false, true),
        ]
        .into_iter()
        .filter_map(|(kind, before, positive)| rest.find(kind).map(|i| (i, kind, before, positive)))
        .min_by_key(|x| x.0)
        {
            let prefix = &rest[..start];
            body.push_str(prefix);
            leading &= prefix.chars().all(|c| c == '(');
            let inner = &rest[start + kind.len()..];
            let end = closing(inner)?;
            let assertion = &inner[..end];
            rest = &inner[end + 1..];
            if before && !leading || !leading && !rest.chars().all(|c| c == ')') {
                return None;
            }
            // End-of-input anchors refer to the whole document, not the
            // artificial end of the slice preceding a candidate.
            let before = before && !matches!(assertion, "$" | r"\z");
            let anchored = if before {
                format!(r"(?:{assertion})\z")
            } else {
                format!(r"\A(?:{assertion})")
            };
            let regex = build(&anchored)?;
            // Keep capture numbering for backreferences after a negative
            // assertion. Positive captures in assertions need real values.
            if positive && regex.captures_len() > 1 {
                return None;
            }
            for _ in 1..regex.captures_len() {
                body.push_str("()")
            }
            guards.push(Guard {
                regex,
                before,
                leading,
                positive,
            });
        }
        if guards.is_empty() {
            return None;
        }
        body.push_str(rest);
        Some(Self {
            body: build(&body)?,
            guards,
        })
    }

    pub(super) fn valid_mark(&self, mark: usize) -> bool {
        self.body.captures_len() > mark && !self.body.is_match("")
    }

    pub(super) fn captures_iter<'a>(
        &'a self,
        text: &'a str,
    ) -> impl Iterator<Item = Captures<'a>> + 'a {
        self.body.captures_iter(text).filter(move |caps| {
            let m = caps.get(0).unwrap();
            self.guards.iter().all(|g| {
                let slice = if g.before {
                    &text[..m.start()]
                } else if g.leading {
                    &text[m.start()..]
                } else {
                    &text[m.end()..]
                };
                g.regex.is_match(slice) == g.positive
            })
        })
    }

    pub(super) fn replace(&self, text: &str, sub: &str) -> String {
        if self.guards.is_empty() {
            return self.body.replace_all(text, sub).into_owned();
        }
        let mut output = String::new();
        let mut prev = 0;
        for captures in self.captures_iter(text) {
            let m = captures.get(0).unwrap();
            output.push_str(&text[prev..m.start()]);
            captures.expand(sub, &mut output);
            prev = m.end();
        }
        output.push_str(&text[prev..]);
        output
    }
}

#[test]
fn guards_preserve_original_offsets_groups_and_unmatched_text() {
    let re = ContextRegex::compile(r"(?<!([a-z]\d{0,2}))((?!(?:x(\d)))(\d+)(?!\w))", true).unwrap();
    assert_eq!(re.replace("🙂 21 a20 3x 45", "[$4]"), "🙂 [21] a20 3x [45]");
    assert_eq!(
        ContextRegex::compile(r"(?<=ab)[xy]+$", true)
            .unwrap()
            .replace("abxy", "z"),
        "abz"
    );
    assert_eq!(
        ContextRegex::compile(r"s(?=t$)", true)
            .unwrap()
            .replace("test", "X"),
        "teXt"
    );
    assert!(ContextRegex::compile(r"a(?=b)c", true).is_none());
    assert_eq!(
        ContextRegex::compile(r"(?<!$)(?!3)\d+€", true)
            .unwrap()
            .replace("31€ or 12€", "amount"),
        "31€ or amount"
    );
}

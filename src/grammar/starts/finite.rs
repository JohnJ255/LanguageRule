//! Bounded expansion for simple whole-word expressions: optional letters,
//! groups, alternatives and positive lists of single letters. Decline every
//! other construct; a missing index only costs an ordinary scan.
use std::{iter::Peekable, str::Chars};

const LIMIT: usize = 32;
type Input<'a> = Peekable<Chars<'a>>;

fn plain(c: char) -> bool {
    super::basic(c) && (c.is_alphanumeric() || matches!(c, '_' | '\''))
}

fn class(input: &mut Input<'_>) -> Option<Vec<String>> {
    let mut letters = Vec::new();
    loop {
        let c = input.next()?;
        if c == ']' {
            return (!letters.is_empty()).then_some(letters);
        }
        // No ranges, negation, escapes, nesting or set operators.
        if !plain(c) || letters.len() == LIMIT {
            return None;
        }
        letters.push(c.to_string());
    }
}

fn expand_group(input: &mut Input<'_>, depth: usize) -> Option<Vec<String>> {
    if depth > 6 {
        return None;
    }
    let mut done = Vec::new();
    let mut words = vec![String::new()];
    loop {
        let mut suffixes = match input.next() {
            None if depth == 0 => break,
            Some(')') if depth > 0 => break,
            Some('|') => {
                if done.len() + words.len() >= LIMIT {
                    return None;
                }
                done.append(&mut words);
                words.push(String::new());
                continue;
            }
            Some('(') => {
                if input.next_if_eq(&'?').is_some() {
                    input.next_if_eq(&':')?;
                }
                expand_group(input, depth + 1)?
            }
            Some('[') => class(input)?,
            Some(c) if plain(c) || c == '-' => vec![c.to_string()],
            _ => return None,
        };
        if input.next_if_eq(&'?').is_some() {
            suffixes.push(String::new());
        }
        let count = words.len() * suffixes.len();
        if done.len() + count > LIMIT {
            return None;
        }
        if suffixes.len() == 1 {
            for word in &mut words {
                word.push_str(&suffixes[0]);
            }
        } else {
            let mut next = Vec::with_capacity(count);
            for word in &words {
                for suffix in &suffixes {
                    next.push(format!("{word}{suffix}"));
                }
            }
            words = next;
        }
    }
    done.extend(words);
    Some(done)
}

pub(super) fn expand(re: &str) -> Option<Box<str>> {
    let body = re.strip_prefix(r"\A(?:")?.strip_suffix(r")\z")?;
    if body.len() > 256 {
        return None;
    }
    let mut words = expand_group(&mut body.chars().peekable(), 0)?;
    if words.iter().any(String::is_empty) {
        return None;
    }
    words.sort_unstable();
    words.dedup();
    let joined = words.join("|").to_lowercase();
    (joined.len() <= 1024).then(|| joined.into_boxed_str())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn expansion_is_complete_or_declined() {
        let keys = |body: &str| expand(&format!(r"\A(?:{body})\z"));
        assert_eq!(keys("an?|the").as_deref(), Some("a|an|the"));
        assert_eq!(
            keys("(?:wh(at|o)|[wt]hen)s?").as_deref(),
            Some("then|thens|what|whats|when|whens|who|whos")
        );
        assert_eq!(keys("М[её]д").as_deref(), Some("мед|мёд"));
        for body in [
            "a?b?",
            "a|",
            "a.*",
            "a{0,1}",
            "a(b",
            "a)b",
            "(?i:abc)",
            "[a-z]",
            "[^z]",
            "[x&&y]",
            "é",
            r"\w+",
            "a?a?a?a?a?a?b",
            "(((((((a)))))))",
        ] {
            assert!(keys(body).is_none(), "{body}");
        }
        assert!(expand("a?b").is_none());
    }
}

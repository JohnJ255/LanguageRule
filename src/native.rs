//! Original standalone rules. Ambiguities should generally yield no hint.
use crate::{Finding, Token};

pub(crate) mod repeated;

pub(crate) fn vowel_sound(t: &Token) -> Option<bool> {
    let word = t.lower.as_str();
    if t.raw.bytes().all(|b| b.is_ascii_uppercase()) {
        if matches!(
            word,
            "nasa" | "nato" | "unesco" | "unicef" | "fifa" | "scuba"
        ) {
            return Some(false);
        }
        if matches!(word, "sql" | "faq" | "gif" | "url" | "herb") {
            return None;
        }
        if word.len() <= 3
            || !word.contains(['a', 'e', 'i', 'o', 'u'])
            || matches!(
                word,
                "html" | "http" | "https" | "isbn" | "usda" | "mri" | "jpeg"
            )
        {
            return Some(
                word.starts_with(['a', 'e', 'f', 'h', 'i', 'l', 'm', 'n', 'o', 'r', 's', 'x']),
            );
        }
        return None;
    }
    // The initial component determines the article, e.g. once-popular.
    // Do not extend the /w/ reading to other words beginning in "onc".
    if word.split('-').next() == Some("once")
        || word.starts_with("one") && !word.starts_with("oner")
        || [
            "euro",
            "ewe",
            "use",
            "user",
            "usual",
            "util",
            "utensil",
            "ubiq",
            "univ",
            "unif",
            "unio",
            "unique",
            "unit",
            "unicorn",
            "uniqu",
            "unanim",
            "unilateral",
            "unified",
        ]
        .iter()
        .any(|p| word.starts_with(p))
    {
        return Some(false);
    }
    if ["hour", "honor", "honour", "honest", "heir", "x-ray"]
        .iter()
        .any(|p| word.starts_with(p))
    {
        return Some(true);
    }
    if word.starts_with("herb") || word.starts_with("historic") || word.starts_with("uni") {
        return None;
    }
    Some(word.starts_with(['a', 'e', 'i', 'o', 'u']))
}

pub(crate) fn pairs(tokens: &[Token], ru: bool, out: &mut Vec<Finding>) {
    let mut stack: Vec<(usize, &str)> = Vec::new();
    let mut report = |i: usize| {
        let t = &tokens[i];
        out.push(Finding::new(
            t.start..t.end,
            "LR_UNPAIRED_DELIMITER",
            "PUNCTUATION",
            if ru {
                "Пунктуация"
            } else {
                "Punctuation"
            },
            if ru {
                "Не найдена парная скобка или кавычка."
            } else {
                "Missing matching bracket or quotation mark."
            },
            vec![],
        ));
    };
    for (i, t) in tokens.iter().enumerate() {
        if stack.last().is_some_and(|(_, end)| *end == t.raw) {
            stack.pop();
            continue;
        }
        match t.raw {
            "(" => stack.push((i, ")")),
            "[" => stack.push((i, "]")),
            "{" => stack.push((i, "}")),
            "«" => stack.push((i, "»")),
            "„" => stack.push((i, "“")),
            "“" => stack.push((i, "”")),
            ")" if i > 0
                && !t.space
                && (matches!(tokens[i - 1].raw, ":" | ";" | "-")
                    || tokens[i - 1].raw.chars().all(|c| c.is_numeric())) => {}
            ")" | "]" | "}" | "»" | "”" => report(i),
            _ => {}
        }
    }
    for (i, _) in stack {
        report(i)
    }
}

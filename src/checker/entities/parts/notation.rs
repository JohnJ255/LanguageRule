//! Single Latin symbols inside Russian prose. Context belongs to a
//! particular position; neither a formula nor a named class licenses a
//! spelling at another occurrence, even on the same line.
use super::{noun_in, spaced, Token};

fn letter(t: &Token) -> bool {
    matches!(t.raw.as_bytes(), [b'a'..=b'z' | b'A'..=b'Z'])
}

fn number(t: &Token) -> bool {
    !t.raw.is_empty() && t.raw.bytes().all(|b| b.is_ascii_digit())
}

fn relation(t: &Token) -> bool {
    matches!(t.raw, "=" | "≠" | "≈" | "≤" | "≥" | "<" | ">")
}

// Traverse only the local run of digits, symbols and operators. A
// coefficient may touch the following variable (3x) but prose and line
// breaks end the expression. Require a relation with both operands;
// an isolated plus or a hyphen is not mathematical evidence.
fn equation(text: &str, ts: &[Token], i: usize) -> bool {
    let linked = |a: &Token, b: &Token| {
        !b.first
            && matches!(text.get(a.end..b.start), Some("" | " "))
            && (!((letter(a) || number(a)) && (letter(b) || number(b)))
                || number(a) && letter(b) && a.end == b.start)
    };
    let algebra = |t: &Token| {
        letter(t)
            || number(t)
            || relation(t)
            || matches!(
                t.raw,
                "+" | "-" | "−" | "×" | "·" | "*" | "/" | "^" | "(" | ")"
            )
    };
    let mut lo = i;
    let mut hi = i;
    while lo > 0 && i - lo < 12 && algebra(&ts[lo - 1]) && linked(&ts[lo - 1], &ts[lo]) {
        lo -= 1;
    }
    while hi + 1 < ts.len() && hi - i < 12 && algebra(&ts[hi + 1]) && linked(&ts[hi], &ts[hi + 1]) {
        hi += 1;
    }
    ts[lo..=hi].windows(3).any(|w| {
        relation(&w[1])
            && (letter(&w[0]) || number(&w[0]) || w[0].raw == ")")
            && (letter(&w[2]) || number(&w[2]) || w[2].raw == "(")
    })
}

fn declared(text: &str, ts: &[Token]) -> bool {
    let [_, dash, rest @ ..] = ts else {
        return false;
    };
    if !matches!(dash.raw, "—" | "–" | "-") {
        return false;
    }
    let Some(first) = rest.first() else {
        return false;
    };
    let nominal = |n: &Token| {
        noun_in(
            n,
            &["число", "переменная", "коэффициент", "параметр", "индекс"],
        )
    };
    // Substantivised adjectives ("переменная") have both analyses.
    (nominal(first) && spaced(text, &ts[..=2]))
        || first.has("ADJ:") && ts.get(3).is_some_and(nominal) && spaced(text, &ts[..=3])
}

pub(super) fn symbol(text: &str, ts: &[Token], i: usize) -> bool {
    let t = &ts[i];
    if !letter(t) {
        return false;
    }
    if equation(text, ts, i) || declared(text, &ts[i..]) {
        return true;
    }
    if let [_, and, last, ..] = &ts[i..] {
        if and.raw == "и"
            && letter(last)
            && spaced(text, &ts[i..=i + 2])
            && declared(text, &ts[i + 2..])
        {
            return true;
        }
    }
    let Some(j) = i.checked_sub(1) else {
        return false;
    };
    let p = &ts[j];
    if spaced(text, &ts[j..=i]) {
        if noun_in(
            p,
            &[
                "число",
                "переменная",
                "параметр",
                "коэффициент",
                "вектор",
                "точка",
                "ось",
                "буква",
                "индекс",
            ],
        ) {
            return true;
        }
        // Case matters for unit symbols. In particular Latin c in
        // prose is not the international symbol for seconds.
        if number(p)
            && matches!(
                t.raw,
                "g" | "m" | "s" | "K" | "A" | "V" | "W" | "N" | "J" | "L"
            )
        {
            return true;
        }
    }
    if !t.raw.as_bytes()[0].is_ascii_uppercase() {
        return false;
    }
    let mut start = i;
    if let Some(n) = ts.get(i + 1) {
        if p.end == t.start
            && t.end == n.start
            && matches!(
                (p.raw, n.raw),
                ("«", "»") | ("„", "“") | ("“", "”") | ("\"", "\"")
            )
        {
            start = j;
        }
    }
    if start > 2
        && ts[start - 2].raw == "не"
        && matches!(ts[start - 1].raw, "ниже" | "выше")
        && spaced(text, &ts[start - 2..=start])
    {
        start -= 2;
    }
    start > 0
        && spaced(text, &ts[start - 1..=start])
        && noun_in(
            &ts[start - 1],
            &[
                "класс",
                "категория",
                "уровень",
                "группа",
                "допуск",
                "вариант",
                "сектор",
                "тип",
                "сорт",
            ],
        )
}

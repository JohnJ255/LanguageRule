//! Explicit allow-list of built-in filters; class names are data, not code.
use super::{Capture, Element, Lexicon, Regex, Result, Token};
use crate::{Language, Speller};
use std::ops::Range;

pub(super) enum Filter {
    RegexAnti(Regex),
    NumberInWord(usize),
    Adverb(usize, usize),
    NewYear {
        day: usize,
        month: usize,
        year: usize,
    },
    NewYearIso(usize),
    Multiword {
        required: Option<Regex>,
        keep_spaces: bool,
    },
    Spaces,
    Ordinal,
    Inn(usize),
    DateRange(usize, usize),
    Suggestions {
        source: Option<usize>,
        tag: Regex,
        exclude: Option<Regex>,
    },
    IsoWeekday {
        date: usize,
        week: usize,
    },
    Future {
        day: usize,
        month: usize,
        year: usize,
    },
    Agreement {
        source: usize,
        target: usize,
        lemma: Regex,
        pos: Regex,
        replace: String,
    },
    Partial {
        index: usize,
        find: Regex,
        pos: Regex,
        prefix: String,
        suffix: String,
        two: bool,
        negate: bool,
    },
    Weekday {
        weekday: usize,
        day: usize,
        month: usize,
        year: Option<usize>,
    },
}

impl Filter {
    pub(super) fn parse(n: Element) -> Result<Self> {
        let args = n.attribute("args").unwrap_or_default();
        let class = n
            .attribute("class")
            .and_then(|s| s.strip_prefix("org.languagetool.rules."))
            .ok_or("Java filter")?;
        let fields = args
            .split_whitespace()
            .map(|p| p.split_once(':').ok_or("filter fields"))
            .collect::<Result<Vec<_>>>()?;
        let field = |key: &str| fields.iter().find_map(|(k, v)| (*k == key).then_some(*v));
        let index = |key| {
            field(key)
                .and_then(|s| s.trim_start_matches('\\').parse::<usize>().ok())
                .and_then(|i| i.checked_sub(1))
                .ok_or("filter index")
        };
        let regex = |key| {
            Regex::new(&format!(r"\A(?:{})\z", field(key).ok_or("filter regex")?))
                .map_err(|_| "filter regex")
        };
        Ok(match class {
            "patterns.RegexAntiPatternFilter" if fields.len() == 1 => Self::RegexAnti(
                regex::RegexBuilder::new(field("antipatterns").ok_or("filter regex")?)
                    .case_insensitive(true)
                    .size_limit(1024 * 1024)
                    .build()
                    .map_err(|_| "filter regex")?,
            ),
            "spelling.multitoken.MultitokenSpellerFilter"
                if fields.len() == 1
                    && (matches!(args, "none:none" | "keepSpaces:true")
                        || field("requireRegexp").is_some()) =>
            {
                Self::Multiword {
                    required: field("requireRegexp")
                        .map(|_| regex("requireRegexp"))
                        .transpose()?,
                    keep_spaces: field("keepSpaces") == Some("true"),
                }
            }
            "en.EnglishNumberInWordFilter" if fields.len() == 1 => {
                Self::NumberInWord(index("word")?)
            }
            "en.AdverbFilter" if fields.len() == 2 => {
                Self::Adverb(index("adverb")?, index("noun")?)
            }
            "en.NewYearDateFilter" if fields.len() == 3 => Self::NewYear {
                day: index("day")?,
                month: index("month")?,
                year: index("year")?,
            },
            "en.YMDNewYearDateFilter" if fields.len() == 1 => Self::NewYearIso(index("date")?),
            "en.FindSuggestionsFilter"
                if fields.iter().all(|(k, _)| {
                    matches!(*k, "wordFrom" | "desiredPostag" | "removeSuggestionsRegexp")
                }) =>
            {
                Self::Suggestions {
                    source: if field("wordFrom") == Some("marker") {
                        None
                    } else {
                        Some(index("wordFrom")?)
                    },
                    tag: regex("desiredPostag")?,
                    exclude: field("removeSuggestionsRegexp")
                        .map(|_| regex("removeSuggestionsRegexp"))
                        .transpose()?,
                }
            }
            "en.DateCheckFilter" if fields.len() == 2 => Self::IsoWeekday {
                date: index("date")?,
                week: index("weekDay")?,
            },
            "UnderlineSpacesFilter" if args == "underlineSpaces:both" => Self::Spaces,
            "en.OrdinalSuffixFilter" if args == "ignored:ignored" => Self::Ordinal,
            "ru.INNNumberFilter" if fields.len() == 1 => Self::Inn(index("inn")?),
            "DateRangeChecker" if fields.len() == 2 => Self::DateRange(index("x")?, index("y")?),
            "ru.FutureDateFilter" | "en.FutureDateFilter" if fields.len() == 3 => Self::Future {
                day: index("day")?,
                month: index("month")?,
                year: index("year")?,
            },
            "ru.AdvancedSynthesizerFilter" if fields.len() == 5 => Self::Agreement {
                source: index("lemmaFrom")?,
                target: index("postagFrom")?,
                lemma: regex("lemmaSelect")?,
                pos: regex("postagSelect")?,
                replace: field("postagReplace").ok_or("filter tag")?.into(),
            },
            "ru.RussianPartialPosTagFilter"
            | "ru.NoDisambiguationRussianPartialPosTagFilter"
            | "en.NoDisambiguationEnglishPartialPosTagFilter"
                if fields.iter().all(|(k, _)| {
                    matches!(
                        *k,
                        "no" | "regexp"
                            | "postag_regexp"
                            | "prefix"
                            | "suffix"
                            | "two_groups_regexp"
                            | "negate_pos"
                    )
                }) =>
            {
                Self::Partial {
                    index: index("no")?,
                    find: regex("regexp")?,
                    pos: regex("postag_regexp")?,
                    prefix: field("prefix").unwrap_or_default().into(),
                    suffix: field("suffix").unwrap_or_default().into(),
                    two: field("two_groups_regexp") == Some("yes"),
                    negate: field("negate_pos") == Some("yes"),
                }
            }
            "ru.DateCheckFilter" | "en.DateCheckFilter" if matches!(fields.len(), 3 | 4) => {
                Self::Weekday {
                    weekday: index("weekDay")?,
                    day: index("day")?,
                    month: index("month")?,
                    year: field("year").map(|_| index("year")).transpose()?,
                }
            }
            _ => return Err("Java filter"),
        })
    }

    pub(super) fn partial_matches(&self, ts: &[Token], path: &[Capture], lex: &Lexicon) -> bool {
        let Self::Partial {
            index,
            find,
            pos,
            prefix,
            suffix,
            two,
            negate,
        } = self
        else {
            return false;
        };
        let Some(token) = path
            .get(*index)
            .and_then(Option::as_ref)
            .and_then(|range| ts.get(range.start))
        else {
            return false;
        };
        // Extract a proper-name stem before normalizing the surface:
        // "post-Rome" has a dictionary reading for Rome, not for rome.
        // Keep the normalized fallback for lowercase-only patterns.
        let Some(caps) = find
            .captures(token.raw)
            .or_else(|| find.captures(&token.lower))
        else {
            return false;
        };
        let Some(stem) = caps.get(1) else {
            return false;
        };
        let second = if *two {
            let Some(tail) = caps.get(2) else {
                return false;
            };
            tail.as_str()
        } else {
            ""
        };
        let part = format!("{prefix}{}{second}{suffix}", stem.as_str());
        let readings = lex.analyze(&part);
        let matched = if readings.is_empty() {
            pos.is_match("UNKNOWN")
        } else {
            readings.iter().any(|r| pos.is_match(&r.pos))
        };
        matched != *negate
    }

    pub(super) fn apply(
        &self,
        text: &str,
        ts: &[Token],
        path: &[Capture],
        lex: &Lexicon,
        speller: &Speller,
        span: &mut Range<usize>,
        message: &mut String,
        suggestions: &mut Vec<String>,
        reference_day: Option<i32>,
    ) -> Option<()> {
        let token = |i: &usize| ts.get(path.get(*i)?.as_ref()?.start);
        match self {
            Self::RegexAnti(re) => {
                if re
                    .find_iter(text)
                    .take_while(|m| m.start() < span.end)
                    .any(|m| m.end() > span.start)
                {
                    return None;
                }
            }
            Self::Multiword {
                required,
                keep_spaces,
            } => {
                let source = &text[span.clone()];
                if source.contains(['\n', '\r']) {
                    return None;
                }
                *suggestions = speller.phrases.replacements(source, speller);
                if let Some(re) = required {
                    suggestions.retain(|s| {
                        source
                            .split_whitespace()
                            .zip(s.split_whitespace())
                            .any(|(a, b)| {
                                a.eq_ignore_ascii_case(b) && re.is_match(&a.to_lowercase())
                            })
                    });
                }
                if *keep_spaces {
                    let spaces: Vec<_> = source
                        .split(|c: char| !c.is_whitespace())
                        .filter(|s| !s.is_empty())
                        .collect();
                    for value in suggestions.iter_mut() {
                        let mut words = value.split_whitespace();
                        let mut preserved = words.next()?.to_owned();
                        for gap in &spaces {
                            preserved.push_str(gap);
                            preserved.push_str(words.next()?)
                        }
                        *value = preserved;
                    }
                }
                if suggestions.is_empty() {
                    return None;
                }
            }
            Self::NumberInWord(i) => {
                let t = token(i)?;
                if text[..t.start].ends_with(['.', '@', '/', '_'])
                    || text[t.end..].starts_with(['@', '/', '_'])
                {
                    return None;
                }
                for candidate in [
                    t.raw.replace('0', "o"),
                    t.raw.replace(|c: char| c.is_ascii_digit(), ""),
                ] {
                    if candidate != t.raw
                        && speller.accepts(&candidate)
                        && !suggestions.contains(&candidate)
                    {
                        suggestions.push(candidate)
                    }
                }
                if suggestions.is_empty() {
                    return None;
                }
            }
            Self::Adverb(a, n) => {
                let adv = token(a)?;
                let noun = token(n)?;
                if noun.has("JJ") || noun.has("VBG") || noun.has("VBN") {
                    return None;
                }
                let base = adv.lower.strip_suffix("ly")?;
                let mut candidates = vec![base.to_owned(), format!("{base}le")];
                if let Some(stem) = base.strip_suffix('i') {
                    candidates.push(format!("{stem}y"))
                }
                if let Some(stem) = base.strip_suffix("al") {
                    candidates.push(stem.into())
                }
                for adjective in candidates {
                    if lex.analyze(&adjective).iter().any(|r| r.pos == "JJ") {
                        suggestions.push(format!("{adjective} {}", noun.raw));
                    }
                }
                if suggestions.is_empty() {
                    return None;
                }
            }
            Self::NewYear { day, month, year } => {
                let y = token(year)?.raw.parse().ok()?;
                let m = month_number(&token(month)?.lower)?;
                let d = token(day)?
                    .raw
                    .trim_end_matches(|c: char| c.is_ascii_alphabetic())
                    .parse()
                    .ok()?;
                let correction = rollover(reference_day?, y, m, d)?.to_string();
                for s in suggestions.iter_mut().chain(std::iter::once(message)) {
                    *s = s.replace("{realYear}", &correction)
                }
            }
            Self::NewYearIso(i) => {
                let mut date = token(i)?.raw.split('-').map(str::parse::<i32>);
                let (y, m, d) = (date.next()?.ok()?, date.next()?.ok()?, date.next()?.ok()?);
                let corrected = rollover(reference_day?, y, m, d)?;
                for s in suggestions.iter_mut().chain(std::iter::once(message)) {
                    *s = s.replace("{realDate}", &format!("{corrected:04}-{m:02}-{d:02}"))
                }
            }
            Self::Suggestions {
                source,
                tag,
                exclude,
            } => {
                let original = match source {
                    Some(i) => token(i)?.raw,
                    None => &text[span.clone()],
                };
                let templates = std::mem::take(suggestions);
                for word in speller.replacements(original) {
                    if word == original
                        || exclude.as_ref().is_some_and(|r| r.is_match(&word))
                        || !lex.analyze(&word).iter().any(|r| tag.is_match(&r.pos))
                    {
                        continue;
                    }
                    if templates.is_empty() {
                        suggestions.push(word)
                    } else {
                        suggestions
                            .extend(templates.iter().map(|s| s.replace("{suggestion}", &word)))
                    }
                }
            }
            Self::IsoWeekday { date, week } => {
                let date = token(date)?;
                let wd = token(week)?;
                let mut fields = date.raw.split('-').map(str::parse::<i32>);
                let (y, m, d) = (
                    fields.next()?.ok()?,
                    fields.next()?.ok()?,
                    fields.next()?.ok()?,
                );
                let actual = weekday_index(y, m, d)?;
                let claimed = weekday_number(&wd.lower)?;
                if claimed == actual {
                    return None;
                }
                let names = [
                    "Monday",
                    "Tuesday",
                    "Wednesday",
                    "Thursday",
                    "Friday",
                    "Saturday",
                    "Sunday",
                ];
                *message = message
                    .replace("{day}", names[claimed])
                    .replace("{realDay}", names[actual]);
                if wd.end <= span.end {
                    suggestions.push(format!("{}{}", names[actual], &text[wd.end..span.end]));
                    let other = d + (claimed as i32 - actual as i32 + 10) % 7 - 3;
                    if weekday_index(y, m, other) == Some(claimed) && span.start <= date.start {
                        suggestions.push(format!(
                            "{}{y:04}-{m:02}-{other:02}",
                            &text[span.start..date.start]
                        ));
                    }
                }
            }
            Self::Inn(i) => {
                let s = token(i)?.raw;
                if !s.bytes().all(|b| b.is_ascii_digit()) {
                    return None;
                }
                let digits = s.bytes().map(|b| (b - b'0') as u32).collect::<Vec<_>>();
                let check = |weights: &[u32]| {
                    weights.iter().zip(&digits).map(|(a, b)| a * b).sum::<u32>() % 11 % 10
                };
                let valid = match digits.len() {
                    10 => check(&[2, 4, 10, 3, 5, 9, 4, 6, 8]) == digits[9],
                    12 => {
                        check(&[7, 2, 4, 10, 3, 5, 9, 4, 6, 8]) == digits[10]
                            && check(&[3, 7, 2, 4, 10, 3, 5, 9, 4, 6, 8]) == digits[11]
                    }
                    _ => return None,
                };
                if valid {
                    return None;
                }
            }
            Self::DateRange(x, y) => {
                if token(x)?.raw.parse::<u32>().ok()? <= token(y)?.raw.parse::<u32>().ok()? {
                    return None;
                }
            }
            Self::Future { day, month, year } => {
                let y = token(year)?.raw.parse().ok()?;
                let m = month_number(&token(month)?.lower)?;
                let d = token(day)?
                    .raw
                    .trim_end_matches(|c: char| c.is_ascii_alphabetic())
                    .parse()
                    .ok()?;
                if day_number(y, m, d)? <= reference_day? {
                    return None;
                }
            }
            Self::Agreement {
                source,
                target,
                lemma,
                pos,
                replace,
            } => {
                let mut variants = std::collections::BTreeSet::new();
                for a in &token(source)?.readings {
                    let Some(left) = lemma.captures(&a.pos) else {
                        continue;
                    };
                    for b in &token(target)?.readings {
                        let Some(right) = pos.captures(&b.pos) else {
                            continue;
                        };
                        let mut tag = replace.clone();
                        for (prefix, groups) in [(r"\a", &left), (r"\b", &right)] {
                            for (i, g) in groups.iter().enumerate().skip(1) {
                                tag = tag.replace(&format!("{prefix}{i}"), g?.as_str());
                            }
                        }
                        // Russian plural adjectives carry number instead of gender.
                        if b.pos.contains(":PL:") {
                            for gender in ["Fem", "Masc", "Neut"] {
                                tag = tag.replace(gender, "PL")
                            }
                        }
                        for form in lex.generate(&a.lemma, |p| p == tag) {
                            for s in suggestions.iter() {
                                let value = s.replace("{suggestion}", &form);
                                if value.to_lowercase() != text[span.clone()].to_lowercase() {
                                    variants.insert(value);
                                }
                            }
                        }
                    }
                }
                if variants.is_empty() {
                    return None;
                }
                *suggestions = variants.into_iter().take(16).collect();
            }
            Self::Spaces => {
                let before = &text[..span.start];
                span.start = before.trim_end_matches([' ', '\t', '\u{a0}']).len();
                span.end = text.len()
                    - text[span.end..]
                        .trim_start_matches([' ', '\t', '\u{a0}'])
                        .len();
            }
            Self::Ordinal => {
                let s = &text[span.clone()];
                let digits = s.trim_end_matches(|c: char| c.is_ascii_alphabetic());
                let corrected = ordinal(digits)?;
                if corrected == s {
                    return None;
                }
                *suggestions = vec![corrected];
            }
            Self::Partial { .. } => self.partial_matches(ts, path, lex).then_some(())?,
            Self::Weekday {
                weekday,
                day,
                month,
                year,
            } => {
                let wd = token(weekday)?;
                let d = token(day)?;
                let m = token(month)?;
                let year = match year {
                    Some(i) => token(i)?.raw.parse::<i32>().ok()?,
                    None => {
                        let day = reference_day?;
                        let mut y = day / 366 + 1;
                        while day_number(y + 1, 1, 1)? <= day {
                            y += 1
                        }
                        *message = message.replace("{currentYear}", &y.to_string());
                        y
                    }
                };
                let month = month_number(&m.lower)?;
                let digits = d.raw.trim_end_matches(|c: char| c.is_ascii_alphabetic());
                let day = digits.parse().ok()?;
                let real = weekday_index(year, month, day)?;
                let claimed = weekday_number(&wd.lower)?;
                if claimed == real {
                    return None;
                }
                let ru = lex.lang == Language::Russian;
                let names = if ru {
                    [
                        "понедельник",
                        "вторник",
                        "среда",
                        "четверг",
                        "пятница",
                        "суббота",
                        "воскресенье",
                    ]
                } else {
                    [
                        "Monday",
                        "Tuesday",
                        "Wednesday",
                        "Thursday",
                        "Friday",
                        "Saturday",
                        "Sunday",
                    ]
                };
                *message = message
                    .replace("{realDay}", names[real])
                    .replace("{day}", names[claimed]);
                if !ru && span.start == wd.start && span.end >= d.end && wd.end <= d.start {
                    span.end = d.end;
                    suggestions.push(format!("{}{}", names[real], &text[wd.end..span.end]));
                    let delta = (claimed as i32 - real as i32 + 10) % 7 - 3;
                    let other = day + delta;
                    if weekday_index(year, month, other) == Some(claimed) {
                        let number = if digits == d.raw {
                            other.to_string()
                        } else {
                            ordinal(&other.to_string())?
                        };
                        suggestions.push(format!("{}{number}", &text[wd.start..d.start]));
                    }
                }
            }
        }
        Some(())
    }
}

fn rollover(now: i32, y: i32, m: i32, d: i32) -> Option<i32> {
    day_number(y, m, d)?;
    let next = y + 1;
    day_number(next, m, d)?;
    (m != 12 && (day_number(next, 1, 1)?..day_number(next, 2, 1)?).contains(&now)).then_some(next)
}
fn ordinal(digits: &str) -> Option<String> {
    let n = digits.bytes().rev().take(2).collect::<Vec<_>>();
    let suffix = match (n.first()?, n.get(1)) {
        (_, Some(b'1')) => "th",
        (b'1', _) => "st",
        (b'2', _) => "nd",
        (b'3', _) => "rd",
        _ => "th",
    };
    Some(format!("{digits}{suffix}"))
}

fn month_number(s: &str) -> Option<i32> {
    if let Ok(n) = s.parse() {
        return Some(n);
    }
    let months = [
        "jan|янв",
        "feb|фев",
        "mar|мар",
        "apr|апр",
        "may|мая|май",
        "jun|июн|ин",
        "jul|июл|ил",
        "aug|авг",
        "sep|сен",
        "oct|окт",
        "nov|ноя",
        "dec|дек",
    ];
    Some(
        months
            .iter()
            .position(|names| names.split('|').any(|p| s.starts_with(p)))? as i32
            + 1,
    )
}

fn weekday_number(s: &str) -> Option<usize> {
    [
        "mo|пн|пон",
        "tu|вт",
        "we|ср",
        "th|чт|чет",
        "fr|пт|пят",
        "sa|сб|суб",
        "su|вс|вос",
    ]
    .iter()
    .position(|names| names.split('|').any(|p| s.starts_with(p)))
}

/// Days since 0001-01-01 (Monday), Gregorian calendar.
pub(super) fn day_number(y: i32, m: i32, d: i32) -> Option<i32> {
    if !(1..=9999).contains(&y) || !(1..=12).contains(&m) {
        return None;
    }
    let leap = y % 4 == 0 && (y % 100 != 0 || y % 400 == 0);
    let months = [
        31,
        28 + i32::from(leap),
        31,
        30,
        31,
        30,
        31,
        31,
        30,
        31,
        30,
        31,
    ];
    let i = (m - 1) as usize;
    if !(1..=months[i]).contains(&d) {
        return None;
    }
    let prev = y - 1;
    Some(365 * prev + prev / 4 - prev / 100 + prev / 400 + months[..i].iter().sum::<i32>() + d - 1)
}
fn weekday_index(y: i32, m: i32, d: i32) -> Option<usize> {
    Some((day_number(y, m, d)? % 7) as usize)
}
pub(super) fn today() -> Option<i32> {
    let elapsed = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .ok()?;
    Some(day_number(1970, 1, 1)? + i32::try_from(elapsed.as_secs() / 86400).ok()?)
}

#[test]
fn calendar_validates_centuries_and_weekdays() {
    let jan = day_number(2032, 1, 31).unwrap();
    assert_eq!(rollover(jan, 2031, 5, 6), Some(2032));
    assert_eq!(rollover(jan + 1, 2031, 5, 6), None);
    assert_eq!(rollover(jan, 2031, 12, 6), None);
    assert_eq!(rollover(jan, 2030, 5, 6), None);
    assert_eq!(rollover(jan, 2031, 2, 29), None);
    assert_eq!(weekday_index(2000, 2, 29), Some(1));
    assert_eq!(weekday_index(1900, 2, 29), None);
    assert_eq!(weekday_index(2024, 1, 1), Some(0));
    assert_eq!(weekday_index(2024, 4, 31), None);
    assert_eq!(ordinal("111").as_deref(), Some("111th"));
    assert_eq!(ordinal("121").as_deref(), Some("121st"));
}

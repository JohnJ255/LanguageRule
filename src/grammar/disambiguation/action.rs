//! Actions operate on pattern captures, never on tokens skipped in gaps.
//! A failed filter must not erase the last interpretation of a word.
use super::{elements, Cache, Capture, Element, Pattern, Result, Test, Token};
use crate::Reading;

pub(super) struct Word {
    pos: Option<String>,
    lemma: Option<String>,
    surface: Option<String>,
}

#[derive(Copy, Clone)]
pub(super) enum Update {
    Add,
    Replace,
    Remove,
}

pub(super) enum Action {
    Select(Test, bool),
    Words(Update, Vec<Word>),
    Retag(String, Option<usize>),
    FilterAll,
    Unify,
    IgnoreSpelling,
}

impl Action {
    pub(super) fn parse(n: Element, p: &Pattern, cache: &mut Cache) -> Result<Self> {
        if n.attributes()
            .any(|a| !matches!(a.name(), "action" | "postag") || a.value().trim().is_empty())
        {
            return Err("invalid action attribute");
        }
        let tag = n.attribute("postag");
        let children = elements(n).collect::<Vec<_>>();
        let name = n.attribute("action");
        if children.is_empty() {
            return Ok(match (name, tag) {
                (Some("filter"), Some(pos)) if p.mark.len() == 1 => {
                    Self::Select(Test::parse(pos, true, true, cache)?, true)
                }
                (Some("remove"), Some(pos)) => {
                    Self::Select(Test::parse(pos, true, true, cache)?, false)
                }
                (Some("add"), Some(pos)) => Self::Words(
                    Update::Add,
                    vec![Word {
                        pos: Some(pos.into()),
                        lemma: None,
                        surface: None,
                    }],
                ),
                (None, Some(pos)) => Self::Retag(pos.into(), None),
                (Some("filterall"), None) => Self::FilterAll,
                (Some("ignore_spelling"), None) => Self::IgnoreSpelling,
                (Some("unify"), None)
                    if p.unify.len() == 1
                        && !p.unify[0].negate
                        && !p.raw
                        && p.unify[0].positions.iter().copied().eq(p.mark.clone()) =>
                {
                    Self::Unify
                }
                _ => return Err("unsupported action or marker width"),
            });
        }
        if tag.is_some() {
            return Err("conflicting action targets");
        }
        if name.is_none() && children.len() == 1 && children[0].has_tag_name("match") {
            let m = children[0];
            let index = m
                .attribute("no")
                .and_then(|s| s.parse::<usize>().ok())
                .and_then(|i| i.checked_sub(1))
                .filter(|i| *i < p.parts.len())
                .ok_or("invalid tag source")?;
            if m.attributes().len() != 2 || elements(m).next().is_some() || p.mark.len() != 1 {
                return Err("invalid tag reference");
            }
            let pos = m
                .attribute("postag")
                .filter(|s| !s.is_empty())
                .ok_or("missing tag")?;
            return Ok(Self::Retag(pos.into(), Some(index)));
        }
        let mode = match name {
            Some("add") => Update::Add,
            Some("remove") => Update::Remove,
            Some("replace") => Update::Replace,
            _ => return Err("expected a word action"),
        };
        if children.len() != p.mark.len()
            && !(matches!(mode, Update::Remove) && children.len() == 1)
        {
            return Err("word action does not fit marker");
        }
        let mut words = Vec::new();
        for child in children {
            if !child.has_tag_name("wd")
                || elements(child).next().is_some()
                || child
                    .attributes()
                    .any(|a| !matches!(a.name(), "pos" | "lemma") || a.value().trim().is_empty())
            {
                return Err("invalid word action");
            }
            let pos = child.attribute("pos").map(String::from);
            let lemma = child.attribute("lemma").map(String::from);
            let surface = child
                .text()
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(String::from);
            if pos.is_none() && (!matches!(mode, Update::Remove) || lemma.is_none()) {
                return Err("missing word tag");
            }
            words.push(Word {
                pos,
                lemma,
                surface,
            });
        }
        Ok(Self::Words(mode, words))
    }

    pub(super) fn apply(
        &self,
        p: &Pattern,
        path: &[Capture],
        ts: &mut [Token],
        budget: &mut usize,
    ) -> Result<()> {
        let shared = if matches!(self, Self::Unify) {
            p.unify[0].shared(ts, path, false, budget)?
        } else {
            Vec::new()
        };
        for position in p.mark.clone() {
            let Some(range) = &path[position] else {
                continue;
            };
            for i in range.clone() {
                if ts[i].raw.is_empty() {
                    continue;
                }
                super::super::spend(budget)?;
                match self {
                    Self::Select(pos, keep) => ts[i].prefer(|s| pos.matches(s, None) == *keep),
                    Self::IgnoreSpelling => ts[i].ignore_spelling = true,
                    Self::FilterAll => {
                        let part = &p.parts[position];
                        let matching = part
                            .tests
                            .iter()
                            .filter(|t| {
                                !matches!(t.tag, Test::Any)
                                    && !t.negate_tag
                                    && t.matches(ts, i, path, p.raw)
                            })
                            .collect::<Vec<_>>();
                        if !matching.is_empty() {
                            ts[i].prefer(|s| matching.iter().any(|t| t.tag.matches(s, None)));
                        }
                    }
                    Self::Unify => {
                        ts[i].prefer(|s| {
                            let masks = p.unify[0].masks(s);
                            shared
                                .iter()
                                .any(|tuple| tuple.iter().zip(&masks).all(|(a, b)| a & b != 0))
                        });
                    }
                    Self::Retag(pos, source) => {
                        let j = match source {
                            Some(k) => match &path[*k] {
                                Some(r) => r.start,
                                None => continue,
                            },
                            None => i,
                        };
                        let src = &ts[j];
                        // If the pattern matched a dictionary reading explicitly,
                        // keep its lemma even after the native pass narrowed it
                        // to a different homograph (e.g. leaves: leaf / leave).
                        let readings = if p.raw {
                            src.original_readings()
                        } else {
                            &src.readings
                        };
                        let lemma = readings
                            .iter()
                            .find(|r| r.pos == *pos)
                            .or_else(|| src.readings.first())
                            .map(|r| r.lemma.clone())
                            .unwrap_or_else(|| src.raw.into());
                        ts[i].set_readings(vec![Reading {
                            lemma,
                            pos: pos.clone(),
                        }]);
                    }
                    Self::Words(mode, words) => {
                        let w = &words[if words.len() == 1 {
                            0
                        } else {
                            position - p.mark.start
                        }];
                        let t = &mut ts[i];
                        if w.surface.as_ref().is_some_and(|s| s != t.raw) {
                            continue;
                        }
                        if matches!(mode, Update::Remove) {
                            let subset = t
                                .readings
                                .iter()
                                .filter(|r| {
                                    w.lemma.as_ref().is_some_and(|l| l != &r.lemma)
                                        || w.pos.as_ref().is_some_and(|pos| pos != &r.pos)
                                })
                                .cloned()
                                .collect();
                            t.set_readings(subset);
                        } else {
                            let word = Reading {
                                lemma: w.lemma.clone().unwrap_or_else(|| t.raw.into()),
                                pos: w.pos.clone().ok_or("missing word tag")?,
                            };
                            let mut next = if matches!(mode, Update::Add) {
                                if t.readings.contains(&word) {
                                    continue;
                                }
                                if t.readings.len() >= 128 {
                                    return Err("context reading limit");
                                }
                                t.readings.clone()
                            } else {
                                vec![]
                            };
                            next.push(word);
                            t.set_readings(next);
                        }
                    }
                }
            }
        }
        Ok(())
    }
}

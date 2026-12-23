//! Dependency evidence independent of word count. Each link binds the suspect
//! word to a neighbour, a governing head or its predicate. Corroboration may
//! move within the same short clause, but must use other tokens. A bare
//! collection of topical words cannot trigger a suggestion.
use super::{adjacent, blocked, frames::*, Rule, Token};

const REACH: usize = 8;

#[derive(Clone, Copy)]
enum Scope {
    Previous,
    Next,
    // To the left of an English noun group or a Russian group of the
    // specified case. No skipping a second noun, preposition or verb.
    English,
    Russian(Slot),
    Recipient,
    Complement(Slot),
    Possessor,
    Predicate,
    Earlier,
    Later,
    Either,
}

#[derive(Clone, Copy)]
pub(super) struct Role(Scope, Slot);

pub(super) const fn prev(cue: Slot) -> Role {
    Role(Scope::Previous, cue)
}
pub(super) const fn next(cue: Slot) -> Role {
    Role(Scope::Next, cue)
}
pub(super) const fn english(cue: Slot) -> Role {
    Role(Scope::English, cue)
}
pub(super) const fn acc(cue: Slot) -> Role {
    Role(Scope::Russian(inanimate("").opt()), cue)
}
pub(super) const fn fem(cue: Slot) -> Role {
    Role(Scope::Russian(adj("", ":Fem:V").opt()), cue)
}
pub(super) const fn gen(cue: Slot) -> Role {
    Role(Scope::Russian(adj("", ":Masc:R").opt()), cue)
}
pub(super) const fn predicate(cue: Slot) -> Role {
    Role(Scope::Predicate, cue)
}
// An animate dative addressee is distinct from a second direct object.
pub(super) const fn transfer(cue: Slot) -> Role {
    Role(Scope::Recipient, cue)
}
// Head of a prepositional complement following the suspect noun.
pub(super) const fn complement(preps: &'static str, cue: Slot) -> Role {
    Role(Scope::Complement(word(preps)), cue)
}
pub(super) const fn owned() -> Role {
    Role(Scope::Possessor, word("my|your|his|her|its|our|their"))
}
pub(super) const fn earlier(cue: Slot) -> Role {
    Role(Scope::Earlier, cue)
}
pub(super) const fn later(cue: Slot) -> Role {
    Role(Scope::Later, cue)
}
pub(super) const fn near(cue: Slot) -> Role {
    Role(Scope::Either, cue)
}

pub(super) struct Link {
    head: Role,
    support: Role,
    additional: Option<Role>,
}

pub(super) const fn link(head: Role, support: Role) -> Link {
    Link {
        head,
        support,
        additional: None,
    }
}

impl Link {
    pub(super) const fn also(self, role: Role) -> Self {
        Self {
            additional: Some(role),
            ..self
        }
    }

    #[cfg(test)]
    pub(super) fn validate(&self) {
        assert!(!matches!(
            self.head.0,
            Scope::Earlier | Scope::Later | Scope::Either
        ));
        self.head.1.validate_cue();
        self.support.1.validate_cue();
        if let Some(role) = self.additional {
            role.1.validate_cue();
        }
    }
}

struct Clause<'a> {
    ts: &'a [Token<'a>],
    start: usize,
    end: usize,
    i: usize,
}

fn boundary(t: &Token) -> bool {
    !t.raw.starts_with(char::is_alphanumeric)
        || matches!(
            t.lower.as_str(),
            "and"
                | "but"
                | "or"
                | "nor"
                | "while"
                | "although"
                | "because"
                | "if"
                | "which"
                | "when"
                | "who"
                | "where"
                | "than"
                | "so"
                | "that"
                | "а"
                | "но"
                | "и"
                | "или"
                | "либо"
                | "зато"
                | "если"
                | "когда"
                | "чтобы"
                | "что"
                | "где"
                | "хотя"
        )
        || t.lower.starts_with("котор")
}

impl<'a> Clause<'a> {
    fn new(text: &str, ts: &'a [Token], i: usize) -> Self {
        let mut start = i;
        let mut end = i;
        while start > 0
            && i - start < REACH
            && adjacent(text, &ts[start - 1], &ts[start])
            && !boundary(&ts[start - 1])
        {
            start -= 1;
        }
        while end + 1 < ts.len()
            && end - i < REACH
            && adjacent(text, &ts[end], &ts[end + 1])
            && !boundary(&ts[end + 1])
        {
            end += 1;
        }
        Self { ts, start, end, i }
    }

    // At most 17 positions incl. the excluded centre; no per-token vectors,
    // unbounded backtracking, or new persistent indices.
    fn positions(&self, role: Role) -> u32 {
        let Role(scope, cue) = role;
        if let Scope::Complement(prep) = scope {
            if self.end < self.i + 2 || !prep.accepts(&self.ts[self.i + 1]) {
                return 0;
            }
            // Do not consume a second preposition, arbitrary intervening
            // nouns or a clause boundary. The head, not the preposition,
            // supplies one independent piece of evidence.
            for j in self.i + 2..=self.end.min(self.i + 5) {
                let t = &self.ts[j];
                if cue.accepts(t) {
                    return 1 << (j - self.start);
                }
                if !(t.has("DT")
                    || t.has("PRP$")
                    || POSSESSOR.accepts(t)
                    || t.has("CD")
                    || t.has("ADJ:")
                    || t.has("JJ") && !t.has("IN"))
                {
                    break;
                }
            }
            return 0;
        }
        let mut mask = 0;
        let mut recipient = false;
        if !matches!(scope, Scope::Next | Scope::Predicate | Scope::Later) {
            for j in (self.start..self.i).rev() {
                let t = &self.ts[j];
                if cue.accepts(t) || matches!(scope, Scope::Possessor) && POSSESSOR.accepts(t) {
                    if matches!(scope, Scope::Recipient) && !recipient {
                        break;
                    }
                    if matches!(scope, Scope::Previous)
                        && j > self.start
                        && !cue.compatible(&self.ts[j - 1])
                    {
                        break;
                    }
                    mask |= 1 << (j - self.start);
                }
                if matches!(scope, Scope::Earlier | Scope::Either) {
                    continue;
                }
                if mask != 0 || self.i - j >= 5 {
                    break;
                }
                let transparent = match scope {
                    Scope::English => {
                        matches!(
                            t.lower.as_str(),
                            "a" | "an"
                                | "the"
                                | "that"
                                | "this"
                                | "some"
                                | "their"
                                | "his"
                                | "her"
                                | "our"
                                | "your"
                                | "my"
                                | "its"
                                | "each"
                                | "both"
                                | "these"
                                | "those"
                                | "any"
                        ) || POSSESSOR.accepts(t)
                            || t.has("JJ")
                            || t.has("RB")
                            || t.has("CD")
                    }
                    Scope::Russian(modifier) => {
                        modifier.accepts(t)
                            || t.has("ADV")
                            || matches!(
                                t.lower.as_str(),
                                "мне" | "ему" | "ей" | "нам" | "вам" | "тебе" | "им" | "себе"
                            )
                    }
                    Scope::Recipient
                        if !recipient
                            && t.readings.iter().any(|r| {
                                r.pos.starts_with("NN:Anim:") && r.pos.ends_with(":D")
                            }) =>
                    {
                        recipient = true;
                        true
                    }
                    Scope::Recipient => inanimate("").opt().accepts(t) || t.has("ADV"),
                    _ => false,
                };
                if !transparent {
                    break;
                }
            }
        }
        if matches!(
            scope,
            Scope::Next | Scope::Predicate | Scope::Later | Scope::Either
        ) {
            for j in self.i + 1..=self.end {
                let t = &self.ts[j];
                if cue.accepts(t) {
                    mask |= 1 << (j - self.start);
                }
                if matches!(scope, Scope::Later | Scope::Either) {
                    continue;
                }
                if mask != 0
                    || matches!(scope, Scope::Next)
                    || j - self.i >= 4
                    || !(t.has("ADV")
                        || t.has("RB")
                        || t.has("MD")
                        || matches!(
                            t.lower.as_str(),
                            "is" | "was"
                                | "were"
                                | "are"
                                | "be"
                                | "been"
                                | "had"
                                | "has"
                                | "have"
                                | "did"
                                | "does"
                                | "do"
                                | "didn't"
                                | "doesn't"
                                | "won't"
                                | "don't"
                                | "не"
                                | "был"
                                | "была"
                                | "были"
                                | "будет"
                                | "будут"
                        ))
                {
                    break;
                }
            }
        }
        mask
    }

    fn matches(&self, link: &Link, nominal: bool) -> bool {
        // The anchor has a unique position; secondary roles may have
        // multiple candidates. Never let one ambiguous reading vote twice.
        let anchor = self.positions(link.head);
        if anchor == 0 {
            return false;
        }
        let support = self.positions(link.support) & !anchor;
        if support == 0 {
            return false;
        }
        let extra = if let Some(role) = link.additional {
            let extra = self.positions(role) & !anchor;
            if extra == 0 || (support | extra).count_ones() < 2 {
                return false;
            }
            extra
        } else {
            0
        };
        // A following noun/adjective may be the actual head (sea salt,
        // right speaker). Only an explicitly parsed right complement or
        // predicate can license it, never a remote topic word.
        if nominal {
            let neighbour = 1 << (self.i + 1 - self.start);
            let consumes = |role: Role, mask: u32| {
                matches!(role.0, Scope::Next | Scope::Predicate) && mask & neighbour != 0
                    || matches!(role.0, Scope::Complement(_))
                        && self.ts[self.i + 1]
                            .original_readings()
                            .iter()
                            .any(|r| r.pos == "IN")
            };
            if !consumes(link.head, anchor)
                && !consumes(link.support, support)
                && !link.additional.is_some_and(|r| consumes(r, extra))
            {
                return false;
            }
        }
        true
    }

    // "on" and "below" can have JJ readings. Only recognise the
    // prepositional reading when a determiner starts its own noun group;
    // never do this for arbitrary JJ/NN or for literal-only evidence.
    fn preposition(&self) -> bool {
        if self.end < self.i + 2 {
            return false;
        }
        let prep = &self.ts[self.i + 1];
        prep.original_readings().iter().any(|r| r.pos == "IN")
            && matches!(
                prep.lower.as_str(),
                "on" | "below"
                    | "at"
                    | "in"
                    | "into"
                    | "over"
                    | "under"
                    | "near"
                    | "above"
                    | "outside"
                    | "inside"
                    | "beside"
                    | "by"
                    | "around"
            )
            && matches!(
                self.ts[self.i + 2].lower.as_str(),
                "a" | "an" | "the" | "my" | "your" | "his" | "her" | "its" | "our" | "their"
            )
    }
}

pub(super) fn confirmed(text: &str, ts: &[Token], i: usize, nominal: bool, rule: &Rule) -> bool {
    if rule.links.is_empty() {
        return false;
    }
    let clause = Clause::new(text, ts, i);
    // Vetoes cover the complete accessible clause plus the ordinary margin.
    // They need not respect the positive boundaries: a disqualifier beyond a
    // comma may still explain the apparently unusual expression.
    let nominal = nominal && !clause.preposition();
    rule.links.iter().any(|link| clause.matches(link, nominal))
        && !blocked(ts, i, rule.veto, Some((clause.start, clause.end)), None)
}

#[cfg(test)]
mod tests {
    use super::*;

    // Abstract tokens keep this independent of either dictionary. In
    // particular, two readings of one cue are not two separate witnesses.
    #[test]
    fn no_reuse_remote_heads_or_cross_clause_corroboration() {
        let link =
            link(prev(word("cue")), near(word("cue|witness"))).also(near(word("cue|context")));
        let matched = |s: &str| {
            let mut end = 0;
            let tokens: Vec<_> = s
                .split_whitespace()
                .map(|raw| {
                    let start = end + s[end..].find(raw).unwrap();
                    end = start + raw.len();
                    let mut token = Token::capture(raw, start, end);
                    token.lower = raw.into();
                    token
                })
                .collect();
            let i = tokens.iter().position(|t| t.raw == "noun").unwrap();
            Clause::new(s, &tokens, i).matches(&link, false)
        };
        for s in [
            "cue cue noun cue",
            "witness cue noun context",
            "cue noun context witness",
            "context witness cue noun",
        ] {
            assert!(matched(s), "{s}");
        }
        for s in [
            "cue noun",
            "cue cue noun",
            "cue noun context",
            "cue noun witness",
            "cue x noun witness context",
            "cue noun witness and context",
            "cue noun witness\ncontext",
            "cue noun witness , context",
            "cue noun witness 2 3 4 5 6 7 8 context",
        ] {
            assert!(!matched(s), "{s}");
        }
    }
}

//! Slots of a single dependency frame, in reading order. No bag-of-words
//! scoring: every required role consumes a different, adjacent token. Optional
//! modifiers license a short gap but never contribute evidence.
use super::{adjacent, Token};

#[derive(Clone, Copy)]
pub(super) struct Slot {
    words: &'static str,
    form: Form,
    optional: bool,
}

#[derive(Clone, Copy)]
enum Form {
    Surface,
    Reading(&'static str, &'static str),
    InanimateObjectAdjective,
    Possessive,
}

pub(super) const fn word(words: &'static str) -> Slot {
    Slot {
        words,
        form: Form::Surface,
        optional: false,
    }
}

pub(super) const fn noun(words: &'static str) -> Slot {
    Slot {
        form: Form::Reading("NN", ""),
        ..word(words)
    }
}

pub(super) const fn verb(words: &'static str) -> Slot {
    Slot {
        form: Form::Reading("VB", ""),
        ..word(words)
    }
}

pub(super) const fn adj(words: &'static str, suffix: &'static str) -> Slot {
    Slot {
        form: Form::Reading("ADJ:", suffix),
        ..word(words)
    }
}

pub(super) const fn inanimate(words: &'static str) -> Slot {
    Slot {
        form: Form::InanimateObjectAdjective,
        ..word(words)
    }
}

// Only optional slots may be unlexicalised. The checker rejoins English
// clitics before spelling; allow one possessor inside the determiner group.
pub(super) const POSSESSOR: Slot = Slot {
    form: Form::Possessive,
    ..word("").opt()
};
pub(super) const ACC_OBJECT: Slot = Slot {
    form: Form::Reading("NN:", ":V"),
    ..word("").opt()
};

impl Slot {
    pub(super) const fn opt(self) -> Self {
        Self {
            optional: true,
            ..self
        }
    }

    fn accepts(self, token: &Token) -> bool {
        let listed = |s: &str| self.words.split('|').any(|w| w == s);
        match self.form {
            Form::Surface => listed(&token.lower),
            // Both рыбный and рыбного can be Masc:V. With an inanimate
            // head the form must coincide with that lemma's nominative,
            // even if disambiguation already removed the Nom reading.
            Form::InanimateObjectAdjective => token.readings.iter().any(|r| {
                r.pos.starts_with("ADJ:")
                    && r.pos.ends_with(":Masc:V")
                    && listed(&r.lemma)
                    && token.original_readings().iter().any(|other| {
                        r.lemma == other.lemma
                            && other.pos.starts_with("ADJ:")
                            && other.pos.ends_with(":Masc:Nom")
                    })
            }),
            Form::Possessive => token.lower.ends_with("'s") || token.lower.ends_with("’s"),
            // Never combine the lemma of one analysis with the case of another.
            Form::Reading(prefix, suffix) => token.readings.iter().any(|r| {
                r.pos.starts_with(prefix)
                    && r.pos.ends_with(suffix)
                    && !r.pos.starts_with("NNP")
                    && (self.words.is_empty() && self.optional || listed(&r.lemma))
            }),
        }
    }
}

pub(super) struct Frame {
    left: &'static [Slot],
    right: &'static [Slot],
}

pub(super) const fn frame(left: &'static [Slot], right: &'static [Slot]) -> Frame {
    Frame { left, right }
}

impl Frame {
    pub(super) fn matches(
        &self,
        text: &str,
        ts: &[Token],
        i: usize,
        threshold: u8,
        nominal: bool,
    ) -> bool {
        if self.right.is_empty() && nominal {
            return false;
        }
        // Walk outwards. If an optional slot could also fit the next
        // mandatory role, prefer missing the hint to searching farther.
        let mut votes = 0;
        let mut pos = i;
        for &slot in self.left.iter().rev() {
            if pos > 0 && adjacent(text, &ts[pos - 1], &ts[pos]) && slot.accepts(&ts[pos - 1]) {
                pos -= 1;
                votes += u8::from(!slot.optional);
            } else if !slot.optional {
                return false;
            }
        }
        pos = i;
        for &slot in self.right {
            if pos + 1 < ts.len()
                && adjacent(text, &ts[pos], &ts[pos + 1])
                && slot.accepts(&ts[pos + 1])
            {
                pos += 1;
                votes += u8::from(!slot.optional);
            } else if !slot.optional {
                return false;
            }
        }
        votes >= threshold
    }

    #[cfg(test)]
    pub(super) fn validate(&self, threshold: u8) {
        let mut votes = 0;
        for side in [self.left, self.right] {
            assert!(side.len() <= 6);
            assert!(side.is_empty() || side.iter().any(|slot| !slot.optional));
            for slot in side {
                if slot.words.is_empty() {
                    assert!(slot.optional);
                } else {
                    assert!(slot
                        .words
                        .split('|')
                        .all(|w| !w.is_empty() && !w.contains(' ')));
                }
                votes += u8::from(!slot.optional);
            }
        }
        assert!(votes >= threshold.max(2));
    }
}

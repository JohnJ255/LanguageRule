//! Spelling evidence for an explicit ё missing from both whole-word graphs.
//! This never supplies a reading or imposes a spelling on undotted text.
use super::Speller;
use crate::{morphology::title, Lexicon};

impl Speller {
    pub(crate) fn attested_yo(&self, word: &str, lex: &Lexicon) -> bool {
        if !word.contains(['ё', 'Ё']) || self.forbidden(word) {
            return false;
        }
        let lower = word.to_lowercase();
        let capitalized = word == title(&lower) || word == word.to_uppercase();
        if word != lower && !capitalized {
            return false;
        }
        if let Some((left, right)) = lower.split_once('-') {
            // Some indefinite pronouns are stored only without dots as
            // a whole, even though the free interrogative has both
            // spellings. Match the entire feature bundle of the two.
            if matches!(right, "нибудь" | "либо" | "то") && left.contains('ё') {
                let plain = lower.replace('ё', "е");
                return self.accepts(&plain)
                    && self.accepts(left)
                    && lex.analyze(left).iter().any(|a| {
                        a.pos.starts_with("ADJ:MPR:")
                            && lex.analyze(&plain).iter().any(|b| {
                                a.pos == b.pos
                                    && b.lemma.split_once('-') == Some((a.lemma.as_str(), right))
                            })
                    });
            }
            // Some listed compound adjectives have only the е spelling,
            // even in the strict graph. Require the *exact* inflection;
            // two independently valid words do not license a new pairing.
            if right.contains('-') || !left.ends_with('о') {
                return false;
            }
            let plain = lower.replace('ё', "е");
            return self.accepts(&plain)
                && lex
                    .analyze(&plain)
                    .iter()
                    .any(|r| r.pos.starts_with("ADJ:Posit:"))
                && [left, right].into_iter().all(|part| {
                    // For each dotted component require a unique strict
                    // spelling with the same readings, not just an е alias.
                    !part.contains('ё')
                        || !self.forbidden(part)
                            && self.missing_yo(&part.replace('ё', "е"), lex).as_deref()
                                == Some(part)
                });
        }
        capitalized && self.given_name_yo(&lower, lex)
    }

    fn given_name_yo(&self, lower: &str, lex: &Lexicon) -> bool {
        let Some(strict) = self.strict_yo.as_ref() else {
            return false;
        };
        if lower.matches('ё').count() != 1 {
            return false;
        }
        let plain = lower.replace('ё', "е");
        let surface = title(&plain);
        if self.forbidden(&surface) || !self.in_graph(strict, &surface) {
            return false;
        }
        // Only the invariant stem of a dictionary given name in -а.
        // In particular an oblique ending cannot acquire the dots.
        lex.analyze(&surface).iter().any(|r| {
            let Some(stem) = r.lemma.strip_suffix('а') else {
                return false;
            };
            if !r.pos.starts_with("NN:Name:") || !plain.starts_with(stem) {
                return false;
            }
            // е and ё have equal UTF-8 widths.
            let dotted = &lower[..stem.len()];
            // One surname alone can witness the wrong vowel (even Ёремин
            // exists). Require both the direct and diminutive derivatives
            // as independently spelled and tagged nominatives.
            dotted.contains('ё')
                && ["ин", "кин"].into_iter().all(|suffix| {
                    let family = format!("{dotted}{suffix}");
                    let name = title(&family);
                    self.in_graph(strict, &name)
                        && !self.forbidden(&name)
                        && lex
                            .analyze(&name)
                            .iter()
                            .any(|f| f.lemma == family && f.pos == "NN:Fam:Masc:Sin:Nom")
                })
        })
    }
}

//! Локальная проверка текста и морфологический анализ без HTTP-сервера.
//!
//! * Для собственных правил передайте словарь и XML в [`Checker::from_text`].
//! * Для русского и английского используйте [`Packs::load`] с отдельно
//!   подготовленными ресурсами и каталогом пакетов.
//! * Для разбора отдельного слова достаточно [`Lexicon::analyze`]. Функция
//!   [`tokenize`] дополнительно учитывает соседние слова при выборе разборов.
//!
//! Словари и правила — доверенные входные данные приложения. Не загружайте
//! их из пользовательского запроса. Проверка экспериментальная: даже отсутствие
//! замечаний не означает, что текст безошибочен.
//!
//! # Собственный язык без внешних файлов
//!
//! В учебном языке после `dai` нужно множественное число. Словарь хранит
//! обе формы, а XML выделяет только слово, которое нужно изменить.
//!
//! ```
//! use languagerule::{tokenize, Checker};
//! use std::collections::HashSet;
//!
//! fn main() -> Result<(), Box<dyn std::error::Error>> {
//!     let checker = Checker::from_text(
//!         "lumo\tlumo\tN:SG\nlumoi\tlumo\tN:PL\n",
//!         r#"<rules><category id="GRAMMAR" name="Согласование">
//!           <rule id="XX_NUMBER">
//!             <pattern><token>dai</token><marker><token postag="N:SG"/></marker></pattern>
//!             <message>Множественное число: <suggestion><match no="2" postag="N:PL"/></suggestion>.</message>
//!           </rule>
//!         </category></rules>"#,
//!     )?;
//!     let text = "🙂 dai lumo.";
//!     let disabled = HashSet::new();
//!     // Предпочтительное написание для одного вызова не отменяет грамматику.
//!     let personal = HashSet::from([String::from("lumo")]);
//!     let hits = checker.check(text, &disabled, &personal)?;
//!     assert_eq!(hits.len(), 1);
//!     let hit = &hits[0];
//!     assert_eq!(hit.rule.id, "XX_NUMBER");
//!     assert_eq!(hit.replacements[0].value, "lumoi");
//!
//!     // Match: позиции в кодовых единицах UTF-16, как в редакторе на JavaScript.
//!     assert_eq!((hit.offset, hit.length), (7, 4));
//!     let units: Vec<_> = text.encode_utf16().collect();
//!     assert_eq!(String::from_utf16(&units[hit.offset..hit.offset + hit.length])?, "lumo");
//!
//!     // Token: байтовые границы в исходной строке Rust. Эмодзи занимает
//!     // четыре байта UTF-8, но только две кодовые единицы UTF-16.
//!     let tokens = tokenize(&checker.lexicon, text);
//!     let token = tokens.iter().find(|t| t.raw == "lumo").unwrap();
//!     assert_eq!((token.start, token.end), (9, 13));
//!     assert_eq!(&text[token.start..token.end], "lumo");
//!
//!     let disabled = HashSet::from(["XX_NUMBER"]);
//!     assert!(checker.check(text, &disabled, &personal)?.is_empty());
//!     Ok(())
//! }
//! ```
mod agreement;
mod checker;
mod compounds;
mod fsa;
mod grammar;
mod morphology;
mod native;
mod packs;
mod phrases;
pub use packs::{Pack, Packs};
mod spelling;
mod tokens;
mod word_choice;
pub use checker::{Category, CheckLevel, Checker, Finding, Match, Replacement, Rule, YoPolicy};
pub use grammar::disambiguation::Rules as ContextRules;
pub use grammar::{Coverage, Grammar};
pub use morphology::{valid_word, Forms, Language, Lexicon, Reading};
pub use spelling::Speller;
pub use tokens::{tokenize, try_tokenize, Token};
pub use word_choice::WordChoice;

//! `entities`: facts about named things from an entities pack (ADR 0019,
//! docs/spec/entities.md). First cut: who directed a film, who wrote a
//! book.
//!
//! The title is looked up among the entities packs only (never as a word:
//! a film called "Alien" is not a sense of "alien"), most popular first;
//! the first thing that has the asked property (a director, an author)
//! answers, with its year. A title the pack does not hold, or holds only
//! as something without that property, is said to be unknown; without an
//! entities pack the reply says so. Both are `Unable`: unhandled, the
//! intent kept, as `define` does without a dictionary.

use talos_core::{Call, Context, Skill, SkillResult};

/// The `entities` handler.
#[derive(Debug, Default)]
pub(crate) struct Entities;

const SKILL: &str = "entities";

const REPLIES: &[&str] = &[
    "director",
    "author",
    "no_pack",
    "unknown_director",
    "unknown_author",
    "unknown_work",
    "ask_work",
    "p_year",
    "word_and",
];

impl Skill for Entities {
    fn id(&self) -> &'static str {
        SKILL
    }

    fn replies(&self) -> &'static [&'static str] {
        REPLIES
    }

    fn handle(&self, cx: &mut Context<'_>, call: &Call<'_>) -> SkillResult {
        match call.intent.as_str() {
            "entities.work" => work(cx, call),
            _ => SkillResult::Decline,
        }
    }
}

#[cfg(not(feature = "knowledge"))]
fn work(_cx: &mut Context<'_>, _call: &Call<'_>) -> SkillResult {
    SkillResult::Unable(talos_core::Message::new("no_pack"))
}

#[cfg(feature = "knowledge")]
fn work(cx: &mut Context<'_>, call: &Call<'_>) -> SkillResult {
    use talos_core::{Expectation, Message};

    use crate::dict::text;

    let Some(title) = text(call.slots, "work").map(crate::dict::unquote) else {
        return SkillResult::Ask(Expectation::slot("work"), Message::new("ask_work"));
    };
    // Set by a rule; a classifier's guess has none, and then either fits.
    let wanted: &[bool] = match text(call.slots, "property") {
        Some("author") => &[true],
        Some("director") => &[false],
        _ => &[false, true],
    };
    imp::answer(cx, call.lang, &title, wanted)
        .unwrap_or_else(|e| SkillResult::Fail(talos_core::SkillError(e.to_string())))
}

#[cfg(feature = "knowledge")]
mod imp {
    use talos_core::knowledge::Knowledge;
    use talos_core::{Context, Error, Lang, Message, SkillResult, Value};

    use super::SKILL;
    use crate::dict::{join, piece};

    /// Leading articles a title may be typed with or without.
    const ARTICLES: &[&str] = &["el ", "la ", "los ", "las ", "the ", "a ", "an "];

    /// The ways to look a typed title up: as typed; with "el" when the
    /// question swallowed it ("el autor del Quijote"); without a leading
    /// article.
    fn readings(title: &str) -> Vec<String> {
        let mut out = vec![title.to_owned()];
        let lower = title.to_lowercase();
        if !ARTICLES.iter().any(|a| lower.starts_with(a)) {
            out.push(format!("el {title}"));
        }
        for article in ARTICLES {
            if lower.starts_with(article) && title.len() > article.len() {
                out.push(title[article.len()..].to_owned());
            }
        }
        out
    }

    pub(super) fn answer(
        cx: &mut Context<'_>,
        lang: Lang,
        title: &str,
        wanted: &[bool],
    ) -> Result<SkillResult, Error> {
        let Some(k) = cx.knowledge().filter(|k| k.has_entities()) else {
            return Ok(SkillResult::Unable(Message::new("no_pack")));
        };
        for reading in readings(title) {
            for thing in k.entities_named(&reading)? {
                for &author in wanted {
                    let predicate = if author { "written_by" } else { "directed_by" };
                    let people = k.entity_objects(&thing, predicate)?;
                    if !people.is_empty() {
                        return reply(cx, k, lang, &thing, &people, author);
                    }
                }
            }
        }
        // Not held, or held without what was asked: said, not guessed.
        let id = match wanted {
            [false] => "unknown_director",
            [true] => "unknown_author",
            _ => "unknown_work",
        };
        Ok(SkillResult::Unable(Message::new(id).var("work", title)))
    }

    fn reply(
        cx: &mut Context<'_>,
        k: &Knowledge,
        lang: Lang,
        thing: &talos_core::knowledge::ConceptId,
        people: &[talos_core::knowledge::ConceptId],
        author: bool,
    ) -> Result<SkillResult, Error> {
        let mut names = Vec::new();
        for person in people {
            if let Some(name) = k.entity_name(person, lang)? {
                names.push(name);
            }
        }
        let Some(work) = k.entity_name(thing, lang)? else {
            return Ok(SkillResult::Decline);
        };
        if names.is_empty() {
            return Ok(SkillResult::Decline);
        }
        let year = k
            .entity_literals(thing, "published")?
            .first()
            .map_or_default(|y| piece(cx, SKILL, lang, "p_year", &[("year", y)]));
        let and = piece(cx, SKILL, lang, "word_and", &[]);
        cx.report("work", Value::Text(work.clone()));
        Ok(SkillResult::Answer(
            Message::new(if author { "author" } else { "director" })
                .var("work", work)
                .var("year", year)
                .var("people", join(&names, &and)),
        ))
    }

    #[cfg(test)]
    mod tests {
        use super::readings;

        #[test]
        fn titles_are_read_with_and_without_their_article() {
            assert_eq!(readings("Quijote"), ["Quijote", "el Quijote"]);
            assert_eq!(readings("The Hobbit"), ["The Hobbit", "Hobbit"]);
        }
    }
}

//! `entities`: facts about named things from an entities pack (ADR 0019,
//! docs/spec/entities.md): who directed a film or wrote a book (and the
//! inverse, the films or books of a person), where a
//! place is, a figure of a place or a language, someone's birth and death,
//! a country's currency and languages, a chemical element's symbol.
//!
//! A name is looked up among the entities packs only (never as a word: a
//! film called "Alien" is not a sense of "alien"), most popular first; the
//! first thing that has the asked property answers. A name the pack does
//! not hold, or holds without that property, is said to be unknown;
//! without an entities pack the reply says so. Both are `Unable`:
//! unhandled, the intent kept, as `define` does without a dictionary.
//! "Who is X" is never this skill's (`wikipedia`).

use talos_core::{Call, Context, Skill, SkillResult};

/// The `entities` handler.
#[derive(Debug, Default)]
pub(crate) struct Entities;

const SKILL: &str = "entities";

const REPLIES: &[&str] = &[
    "director",
    "author",
    "capital",
    "capital_many",
    "country",
    "located_in",
    "continent",
    "mouth",
    "body_of_water",
    "population",
    "area",
    "elevation",
    "length",
    "speakers",
    "born_on",
    "died_on",
    "born_in",
    "died_in",
    "nationality",
    "occupation",
    "currency",
    "currency_many",
    "official_language",
    "official_language_many",
    "symbol",
    "atomic_number",
    "no_pack",
    "unknown_director",
    "unknown_author",
    "unknown_work",
    "unknown_fact",
    "ask_work",
    "ask_subject",
    "p_year",
    "p_where",
    "p_day",
    "p_year_only",
    "p_bc",
    "word_and",
    "did_you_mean",
    "did_you_mean_two",
    "suggestion_declined",
    "works_author",
    "works_author_some",
    "works_director",
    "works_director_some",
    "p_work",
    "unknown_books",
    "unknown_films",
    "unknown_works",
    "ask_person",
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
            "entities.works" => works(cx, call),
            "entities.place" | "entities.figure" | "entities.life" | "entities.country"
            | "entities.element" => fact(cx, call),
            _ => SkillResult::Decline,
        }
    }
}

#[cfg(not(feature = "knowledge"))]
fn work(_cx: &mut Context<'_>, call: &Call<'_>) -> SkillResult {
    // «¿y de Francia?» follows nothing here: another skill's, if any.
    if call.slots.contains_key("follow") {
        return SkillResult::Decline;
    }
    SkillResult::Unable(talos_core::Message::new("no_pack"))
}

#[cfg(not(feature = "knowledge"))]
fn works(_cx: &mut Context<'_>, call: &Call<'_>) -> SkillResult {
    // «¿y de Francia?» follows nothing here: another skill's, if any.
    if call.slots.contains_key("follow") {
        return SkillResult::Decline;
    }
    SkillResult::Unable(talos_core::Message::new("no_pack"))
}

#[cfg(not(feature = "knowledge"))]
fn fact(_cx: &mut Context<'_>, call: &Call<'_>) -> SkillResult {
    // «¿y de Francia?» follows nothing here: another skill's, if any.
    if call.slots.contains_key("follow") {
        return SkillResult::Decline;
    }
    SkillResult::Unable(talos_core::Message::new("no_pack"))
}

#[cfg(feature = "knowledge")]
fn work(cx: &mut Context<'_>, call: &Call<'_>) -> SkillResult {
    use talos_core::{Expectation, Message};

    use crate::dict::text;

    // Set by a rule; a classifier's guess has none, and then either fits.
    let wanted: &[bool] = match text(call.slots, "property") {
        Some("author") => &[true],
        Some("director") => &[false],
        _ => &[false, true],
    };
    let Some(title) = named(call.slots, "work").map(crate::dict::unquote) else {
        // «¿y quién la dirigió?»: the thing of the last answer, if recent.
        if let Some(thing) = cx.conversation().last_entity().cloned()
            && !cx.guessed()
        {
            return imp::answer_work_of(cx, call.lang, &thing, wanted)
                .unwrap_or_else(|e| SkillResult::Fail(talos_core::SkillError(e.to_string())));
        }
        return SkillResult::Ask(Expectation::slot("work"), Message::new("ask_work"));
    };
    // The answer to "did you mean?": no is the end of it; yes asks again
    // with the offered name, and offers nothing a second time.
    let confirmed = call.slots.get("confirm").and_then(talos_core::Value::as_confirm);
    if confirmed == Some(false) || title == imp::NEITHER {
        return SkillResult::Answer(Message::new("suggestion_declined"));
    }
    let offer = imp::Offer {
        allowed: confirmed.is_none(),
        property: call.slots.get("property").cloned(),
    };
    imp::answer_work(cx, call.lang, &title, wanted, &offer)
        .unwrap_or_else(|e| SkillResult::Fail(talos_core::SkillError(e.to_string())))
}

/// Who "what did you write?" asks about: not a person of the pack, and
/// not this skill's.
#[cfg(feature = "knowledge")]
const PRONOUNS: &[&str] = &[
    "you", "i", "we", "he", "she", "they", "it", "him", "her", "them", "me", "tu", "tú",
    "usted", "yo", "el", "él", "ella", "ellos", "ellas",
];

#[cfg(feature = "knowledge")]
/// Words that point at the last answer's subject («¿cuándo nació él?»,
/// "who directed it?") rather than name one.
const POINTERS: &[&str] = &[
    "he", "she", "they", "it", "him", "her", "them", "that", "this", "that one", "el", "él",
    "ella", "ellos", "ellas", "eso", "esto", "esa", "ese",
];

#[cfg(feature = "knowledge")]
/// The named slot, unless it only points back («he», «ella»).
fn named<'a>(slots: &'a talos_core::Slots, slot: &str) -> Option<&'a str> {
    crate::dict::text(slots, slot)
        .filter(|text| !POINTERS.contains(&text.trim().to_lowercase().as_str()))
}

#[cfg(feature = "knowledge")]
fn works(cx: &mut Context<'_>, call: &Call<'_>) -> SkillResult {
    use talos_core::{Expectation, Message};

    use crate::dict::text;

    let Some(person) = text(call.slots, "person").map(crate::dict::unquote) else {
        // «¿qué más ha dirigido?»: the person of the last answer, if recent.
        if let Some(thing) = cx.conversation().last_entity().cloned()
            && !cx.guessed()
        {
            let wanted: &[bool] = match text(call.slots, "property") {
                Some("author") => &[true],
                Some("director") => &[false],
                _ => &[true, false],
            };
            return imp::answer_works_of(cx, call.lang, &thing, wanted)
                .unwrap_or_else(|e| SkillResult::Fail(talos_core::SkillError(e.to_string())));
        }
        return SkillResult::Ask(Expectation::slot("person"), Message::new("ask_person"));
    };
    if PRONOUNS.contains(&person.to_lowercase().as_str()) {
        // "what else did he direct?" about the person of the last answer;
        // "what did you write?" is not this skill's.
        let me = ["you", "i", "we", "me", "tu", "tú", "usted", "yo"];
        if !me.contains(&person.to_lowercase().as_str())
            && let Some(thing) = cx.conversation().last_entity().cloned()
        {
            let wanted: &[bool] = match text(call.slots, "property") {
                Some("author") => &[true],
                Some("director") => &[false],
                _ => &[true, false],
            };
            return imp::answer_works_of(cx, call.lang, &thing, wanted)
                .unwrap_or_else(|e| SkillResult::Fail(talos_core::SkillError(e.to_string())));
        }
        return SkillResult::Decline;
    }
    let confirmed = call.slots.get("confirm").and_then(talos_core::Value::as_confirm);
    if confirmed == Some(false) || person == imp::NEITHER {
        return SkillResult::Answer(Message::new("suggestion_declined"));
    }
    let offer = imp::Offer {
        allowed: confirmed.is_none(),
        property: call.slots.get("property").cloned(),
    };
    // Set by a rule. A classifier's guess carries the intent's usual one
    // («libros de X» and «películas de X» alike), so on a guess either
    // fits, and the kind the person has more of answers.
    let wanted: &[bool] = match text(call.slots, "property") {
        _ if cx.guessed() => &[true, false],
        Some("author") => &[true],
        Some("director") => &[false],
        _ => &[true, false],
    };
    let loose = text(call.slots, "loose").is_some();
    imp::answer_works(cx, call.lang, &person, wanted, loose, &offer)
        .unwrap_or_else(|e| SkillResult::Fail(talos_core::SkillError(e.to_string())))
}

#[cfg(feature = "knowledge")]
fn fact(cx: &mut Context<'_>, call: &Call<'_>) -> SkillResult {
    use talos_core::{Expectation, Message};

    use crate::dict::text;

    if let Some(result) = follow_swap(cx, call) {
        return result;
    }
    let wanted: Vec<&imp::Property> = match text(call.slots, "property") {
        Some(name) => imp::PROPERTIES.iter().filter(|p| p.name == name).collect(),
        // A guess has no property: any of the intent's, in table order.
        None => imp::PROPERTIES
            .iter()
            .filter(|p| p.intent == call.intent.as_str())
            .collect(),
    };
    let Some(subject) = named(call.slots, "subject").map(crate::dict::unquote) else {
        // «¿y cuántos habitantes tiene?»: the thing of the last answer, if
        // recent; else asked, as before.
        if let Some(thing) = cx.conversation().last_entity().cloned()
            && !cx.guessed()
        {
            return imp::answer_fact_of(cx, call.lang, &thing, &wanted)
                .unwrap_or_else(|e| SkillResult::Fail(talos_core::SkillError(e.to_string())));
        }
        return SkillResult::Ask(Expectation::slot("subject"), Message::new("ask_subject"));
    };
    let confirmed = call.slots.get("confirm").and_then(talos_core::Value::as_confirm);
    if confirmed == Some(false) || subject == imp::NEITHER {
        return SkillResult::Answer(Message::new("suggestion_declined"));
    }
    let offer = imp::Offer {
        allowed: confirmed.is_none(),
        property: call.slots.get("property").cloned(),
    };
    imp::answer_fact(cx, call.lang, &subject, &wanted, &offer)
        .unwrap_or_else(|e| SkillResult::Fail(talos_core::SkillError(e.to_string())))
}

/// «¿y de Francia?», "what about Lyon?": the question of the last turn,
/// an answered fact about a place, person, country or element, about the
/// subject named now; the one rule for it is `entities.place`'s, and the
/// question is answered as the last turn's property. Otherwise not entities' (`Decline`), so another skill's
/// follow-up («¿y en Londres?» after the time) can take it; so is a name
/// the pack does not hold («¿y Pepe?»). `None` when the message is not such
/// a follow-up.
#[cfg(feature = "knowledge")]
fn follow_swap(cx: &mut Context<'_>, call: &Call<'_>) -> Option<SkillResult> {
    use crate::dict::text;

    text(call.slots, "follow")?;
    let Some(last) = cx.conversation().last_entity().cloned() else {
        return Some(SkillResult::Decline);
    };
    let previous = cx.conversation().last_intent().map(talos_core::IntentId::as_str);
    let named = text(call.slots, "subject").map(crate::dict::unquote);
    let Some(named) = named.filter(|name| imp::held(cx, name)) else {
        return Some(SkillResult::Decline);
    };
    if previous != Some(last.intent.as_str()) {
        return Some(SkillResult::Decline);
    }
    // Works and people are asked about by name: "what about The Matrix?"
    // is not read as "who directed The Matrix?".
    if matches!(last.intent.as_str(), "entities.work" | "entities.works") {
        return Some(SkillResult::Decline);
    }
    let mut slots = talos_core::Slots::new();
    slots.insert("subject".to_owned(), talos_core::Value::Text(named));
    if let Some(property) = last.property {
        slots.insert("property".to_owned(), talos_core::Value::Text(property));
    }
    let intent = talos_core::IntentId(last.intent);
    let again = Call {
        intent: &intent,
        lang: call.lang,
        slots: &slots,
        text: call.text,
    };
    Some(fact(cx, &again))
}

#[cfg(feature = "knowledge")]
mod imp {
    use talos_core::knowledge::{ConceptId, Knowledge};
    use talos_core::{Choice, Context, Error, Expectation, Lang, Message, SkillResult, Value};

    use super::SKILL;
    use crate::dict::{capitalise, join, piece};

    /// What a value is, and so how it is written.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub(super) enum Shape {
        /// Other things, by name.
        Items,
        /// A date (`1907-07-06T00:00:00Z`).
        Date,
        /// A count (people, speakers), dated by the snapshot.
        Count,
        /// An area in m², written in km².
        Area,
        /// A length in m, written in km.
        Length,
        /// An elevation in m.
        Elevation,
        /// As written (a symbol, an atomic number).
        Text,
    }

    /// One property the skill answers.
    #[derive(Debug)]
    pub(super) struct Property {
        /// The `property` slot's value, set by the patterns.
        pub(super) name: &'static str,
        /// The intent it belongs to.
        pub(super) intent: &'static str,
        /// The pack's predicate.
        predicate: &'static str,
        shape: Shape,
        /// Whether the place's country is named beside it (a figure of a
        /// place whose name others share).
        qualified: bool,
    }

    const fn prop(
        name: &'static str,
        intent: &'static str,
        predicate: &'static str,
        shape: Shape,
        qualified: bool,
    ) -> Property {
        Property {
            name,
            intent,
            predicate,
            shape,
            qualified,
        }
    }

    pub(super) const PROPERTIES: &[Property] = &[
        prop("capital", "entities.place", "capital", Shape::Items, false),
        prop("country", "entities.place", "country", Shape::Items, false),
        prop("located_in", "entities.place", "located_in", Shape::Items, false),
        prop("continent", "entities.place", "continent", Shape::Items, false),
        prop("mouth", "entities.place", "mouth", Shape::Items, false),
        prop("body_of_water", "entities.place", "body_of_water", Shape::Items, false),
        prop("population", "entities.figure", "population", Shape::Count, true),
        prop("area", "entities.figure", "area", Shape::Area, true),
        prop("elevation", "entities.figure", "elevation", Shape::Elevation, true),
        prop("length", "entities.figure", "length", Shape::Length, false),
        prop("speakers", "entities.figure", "speakers", Shape::Count, false),
        prop("born_on", "entities.life", "born_on", Shape::Date, false),
        prop("born_in", "entities.life", "born_in", Shape::Items, false),
        prop("died_on", "entities.life", "died_on", Shape::Date, false),
        prop("died_in", "entities.life", "died_in", Shape::Items, false),
        prop("nationality", "entities.life", "nationality", Shape::Items, false),
        prop("occupation", "entities.life", "occupation", Shape::Items, false),
        prop("currency", "entities.country", "currency", Shape::Items, false),
        prop("official_language", "entities.country", "official_language", Shape::Items, false),
        prop("symbol", "entities.element", "symbol", Shape::Text, false),
        prop("atomic_number", "entities.element", "atomic_number", Shape::Text, false),
    ];

    /// Leading words a name may be typed with or without.
    const LEADS: &[&str] = &[
        "el ", "la ", "los ", "las ", "the ", "a ", "an ", "rio ", "río ", "river ", "isla de ",
        "isla ",
    ];

    /// The ways to look a typed name up: as typed; with "el" when the
    /// question swallowed it ("el autor del Quijote"); without a leading
    /// article or common noun ("el río Ebro", "the Thames").
    fn readings(name: &str) -> Vec<String> {
        let mut out = vec![name.to_owned()];
        let lower = name.to_lowercase();
        if !LEADS.iter().any(|a| lower.starts_with(a)) {
            out.push(format!("el {name}"));
        }
        let mut rest = name;
        loop {
            let l = rest.to_lowercase();
            let Some(lead) = LEADS.iter().find(|a| l.starts_with(*a)) else {
                break;
            };
            rest = &rest[lead.len()..];
            if !rest.is_empty() {
                out.push(rest.to_owned());
            }
        }
        out
    }

    fn store<'k>(cx: &Context<'k>) -> Option<&'k Knowledge> {
        cx.knowledge().filter(|k| k.has_entities())
    }

    pub(super) fn answer_work(
        cx: &mut Context<'_>,
        lang: Lang,
        title: &str,
        wanted: &[bool],
        offer: &Offer,
    ) -> Result<SkillResult, Error> {
        let Some(k) = store(cx) else {
            return Ok(SkillResult::Unable(Message::new("no_pack")));
        };
        for reading in readings(title) {
            for thing in k.entities_named(&reading)? {
                for &author in wanted {
                    let predicate = if author { "written_by" } else { "directed_by" };
                    let people = k.entity_objects(&thing, predicate)?;
                    if !people.is_empty() {
                        return work_reply(cx, k, lang, &thing, &people, author);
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
        let predicates: Vec<&str> = wanted
            .iter()
            .map(|&author| if author { "written_by" } else { "directed_by" })
            .collect();
        let has = |thing: &ConceptId| -> Result<bool, Error> {
            for predicate in &predicates {
                if !k.entity_objects(thing, predicate)?.is_empty() {
                    return Ok(true);
                }
            }
            Ok(false)
        };
        suggest(cx, k, lang, title, "work", id, offer, has)
    }

    /// Whether the pack holds a thing by this name, in any reading.
    pub(super) fn held(cx: &Context<'_>, name: &str) -> bool {
        let Some(k) = store(cx) else {
            return false;
        };
        readings(name)
            .iter()
            .any(|reading| k.entities_named(reading).is_ok_and(|found| !found.is_empty()))
    }

    /// The work of the last answer: who directed or wrote it.
    pub(super) fn answer_work_of(
        cx: &mut Context<'_>,
        lang: Lang,
        thing: &talos_core::Entity,
        wanted: &[bool],
    ) -> Result<SkillResult, Error> {
        let Some(k) = store(cx) else {
            return Ok(SkillResult::Unable(Message::new("no_pack")));
        };
        let concept = ConceptId::new(thing.concept.clone());
        for &author in wanted {
            let predicate = if author { "written_by" } else { "directed_by" };
            let people = k.entity_objects(&concept, predicate)?;
            if !people.is_empty() {
                return work_reply(cx, k, lang, &concept, &people, author);
            }
        }
        let id = match wanted {
            [false] => "unknown_director",
            [true] => "unknown_author",
            _ => "unknown_work",
        };
        let name = k.entity_name(&concept, lang)?.unwrap_or_else(|| thing.name.clone());
        cx.report("work", Value::Text(name.clone()));
        Ok(SkillResult::Unable(Message::new(id).var("work", name)))
    }

    /// The person of the last answer: the films or books they made.
    pub(super) fn answer_works_of(
        cx: &mut Context<'_>,
        lang: Lang,
        thing: &talos_core::Entity,
        wanted: &[bool],
    ) -> Result<SkillResult, Error> {
        let Some(k) = store(cx) else {
            return Ok(SkillResult::Unable(Message::new("no_pack")));
        };
        let concept = ConceptId::new(thing.concept.clone());
        let predicate = |author: bool| if author { "written_by" } else { "directed_by" };
        let mut found: Vec<(bool, Vec<ConceptId>)> = Vec::new();
        for &author in wanted {
            found.push((author, k.entity_subjects(&concept, predicate(author))?));
        }
        found.sort_by_key(|(author, works)| (std::cmp::Reverse(works.len()), !author));
        if found.iter().all(|(_, works)| works.is_empty()) {
            // «¿quién escribió Drácula?» «¿qué más escribió?»: the work's one
            // author (or director) is meant.
            for &author in wanted {
                if let [person] = k.entity_objects(&concept, predicate(author))?.as_slice() {
                    let works = k.entity_subjects(person, predicate(author))?;
                    if let Some(result) = works_reply(cx, k, lang, person, &works, author)? {
                        return Ok(result);
                    }
                }
            }
        }
        for (author, works) in found {
            if !works.is_empty()
                && let Some(result) = works_reply(cx, k, lang, &concept, &works, author)?
            {
                return Ok(result);
            }
        }
        let id = match wanted {
            [true] => "unknown_books",
            [false] => "unknown_films",
            _ => "unknown_works",
        };
        let name = k.entity_name(&concept, lang)?.unwrap_or_else(|| thing.name.clone());
        cx.report("person", Value::Text(name.clone()));
        Ok(SkillResult::Unable(Message::new(id).var("person", name)))
    }

    /// The thing of the last answer: one of the properties asked. A
    /// property it does not have (the capital of a person) is said, as for
    /// a thing named; no other thing is looked for.
    pub(super) fn answer_fact_of(
        cx: &mut Context<'_>,
        lang: Lang,
        thing: &talos_core::Entity,
        wanted: &[&Property],
    ) -> Result<SkillResult, Error> {
        let Some(k) = store(cx) else {
            return Ok(SkillResult::Unable(Message::new("no_pack")));
        };
        let concept = ConceptId::new(thing.concept.clone());
        for property in wanted {
            if let Some(result) = fact_reply(cx, k, lang, &concept, property)? {
                return Ok(result);
            }
        }
        let name = k.entity_name(&concept, lang)?.unwrap_or_else(|| thing.name.clone());
        cx.report("subject", Value::Text(name.clone()));
        Ok(SkillResult::Unable(Message::new("unknown_fact").var("subject", name)))
    }

    /// How many works a person's answer lists.
    const LISTED: usize = 5;

    pub(super) fn answer_works(
        cx: &mut Context<'_>,
        lang: Lang,
        person: &str,
        wanted: &[bool],
        loose: bool,
        offer: &Offer,
    ) -> Result<SkillResult, Error> {
        let predicate = |author: bool| if author { "written_by" } else { "directed_by" };
        let Some(k) = store(cx) else {
            return Ok(SkillResult::Unable(Message::new("no_pack")));
        };
        for reading in readings(person) {
            for thing in k.entities_named(&reading)? {
                // The kind the person has more of, books on a tie.
                let mut found: Vec<(bool, Vec<ConceptId>)> = Vec::new();
                for &author in wanted {
                    found.push((author, k.entity_subjects(&thing, predicate(author))?));
                }
                found.sort_by_key(|(author, works)| (std::cmp::Reverse(works.len()), !author));
                for (author, works) in found {
                    if !works.is_empty()
                        && let Some(result) = works_reply(cx, k, lang, &thing, &works, author)?
                    {
                        return Ok(result);
                    }
                }
            }
        }
        let id = match wanted {
            [true] => "unknown_books",
            [false] => "unknown_films",
            _ => "unknown_works",
        };
        let has = |thing: &ConceptId| -> Result<bool, Error> {
            for &author in wanted {
                if !k.entity_subjects(thing, predicate(author))?.is_empty() {
                    return Ok(true);
                }
            }
            Ok(false)
        };
        let result = suggest(cx, k, lang, person, "person", id, offer, has)?;
        // «películas de miedo» reads a topic, not a person: not this
        // skill's, unless a close name was offered.
        if loose && matches!(result, SkillResult::Unable(_)) {
            return Ok(SkillResult::Decline);
        }
        Ok(result)
    }

    /// The most popular of a person's works ([`LISTED`]), in the order
    /// they came out (those without a year last); "some" when the pack
    /// holds more.
    fn works_reply(
        cx: &mut Context<'_>,
        k: &Knowledge,
        lang: Lang,
        person: &ConceptId,
        works: &[ConceptId],
        author: bool,
    ) -> Result<Option<SkillResult>, Error> {
        let Some(name) = k.entity_name(person, lang)? else {
            return Ok(None);
        };
        let mut listed: Vec<(Option<i64>, String)> = Vec::new();
        for work in works {
            if listed.len() == LISTED {
                break;
            }
            if let Some(title) = k.entity_name(work, lang)?.map(|t| bare_title(&t)) {
                let year = k
                    .entity_literals(work, "published")?
                    .first()
                    .and_then(|d| year_of(d))
                    .and_then(|y| y.parse::<i64>().ok());
                listed.push((year, title));
            }
        }
        if listed.is_empty() {
            return Ok(None);
        }
        listed.sort_by_key(|(year, _)| year.unwrap_or(i64::MAX));
        let written: Vec<String> = listed
            .iter()
            .map(|(year, title)| {
                let year = year.map_or_default(|y| {
                    let y = y.to_string();
                    piece(cx, SKILL, lang, "p_year", &[("year", &y)])
                });
                piece(cx, SKILL, lang, "p_work", &[("title", title), ("year", &year)])
            })
            .collect();
        let and = piece(cx, SKILL, lang, "word_and", &[]);
        let some = works.len() > listed.len();
        let id = match (author, some) {
            (true, false) => "works_author",
            (true, true) => "works_author_some",
            (false, false) => "works_director",
            (false, true) => "works_director_some",
        };
        cx.report("person", Value::Text(name.clone()));
        cx.remember_entity(talos_core::Entity {
            concept: person.as_str().to_owned(),
            name: name.clone(),
            intent: "entities.works".to_owned(),
            property: Some(if author { "author" } else { "director" }.to_owned()),
        });
        Ok(Some(SkillResult::Answer(
            Message::new(id)
                .var("person", name)
                .var("works", join(&written, &and)),
        )))
    }

    /// A title without the note Wikidata adds to tell it apart («Mariana
    /// Pineda (obra de teatro)»): the list already says what it is.
    fn bare_title(title: &str) -> String {
        match title.rsplit_once(" (") {
            Some((head, tail)) if tail.ends_with(')') && !head.is_empty() => head.to_owned(),
            _ => title.to_owned(),
        }
    }

    fn names(k: &Knowledge, things: &[ConceptId], lang: Lang) -> Result<Vec<String>, Error> {
        let mut out = Vec::new();
        for thing in things {
            if let Some(name) = k.entity_name(thing, lang)? {
                out.push(name);
            }
        }
        Ok(out)
    }

    fn work_reply(
        cx: &mut Context<'_>,
        k: &Knowledge,
        lang: Lang,
        thing: &ConceptId,
        people: &[ConceptId],
        author: bool,
    ) -> Result<SkillResult, Error> {
        let people = names(k, people, lang)?;
        let Some(work) = k.entity_name(thing, lang)? else {
            return Ok(SkillResult::Decline);
        };
        if people.is_empty() {
            return Ok(SkillResult::Decline);
        }
        let year = k
            .entity_literals(thing, "published")?
            .first()
            .and_then(|d| year_of(d))
            .map_or_default(|y| piece(cx, SKILL, lang, "p_year", &[("year", &y)]));
        let and = piece(cx, SKILL, lang, "word_and", &[]);
        cx.report("work", Value::Text(work.clone()));
        cx.remember_entity(talos_core::Entity {
            concept: thing.as_str().to_owned(),
            name: work.clone(),
            intent: "entities.work".to_owned(),
            property: Some(if author { "author" } else { "director" }.to_owned()),
        });
        Ok(SkillResult::Answer(
            Message::new(if author { "author" } else { "director" })
                .var("work", work)
                .var("year", year)
                .var("people", join(&people, &and)),
        ))
    }

    pub(super) fn answer_fact(
        cx: &mut Context<'_>,
        lang: Lang,
        subject: &str,
        wanted: &[&Property],
        offer: &Offer,
    ) -> Result<SkillResult, Error> {
        let Some(k) = store(cx) else {
            return Ok(SkillResult::Unable(Message::new("no_pack")));
        };
        for reading in readings(subject) {
            for thing in k.entities_named(&reading)? {
                for property in wanted {
                    if let Some(result) = fact_reply(cx, k, lang, &thing, property)? {
                        return Ok(result);
                    }
                }
            }
        }
        let has = |thing: &ConceptId| -> Result<bool, Error> {
            for property in wanted {
                let held = if property.shape == Shape::Items {
                    !k.entity_objects(thing, property.predicate)?.is_empty()
                } else {
                    !k.entity_literals(thing, property.predicate)?.is_empty()
                };
                if held {
                    return Ok(true);
                }
            }
            Ok(false)
        };
        suggest(cx, k, lang, subject, "subject", "unknown_fact", offer, has)
    }

    /// Whether a miss may offer a close name, and what the question keeps
    /// for the answer that takes it up.
    pub(super) struct Offer {
        /// Not when the user already took up an offer.
        pub(super) allowed: bool,
        /// The asked property, carried to that answer.
        pub(super) property: Option<Value>,
    }

    /// The value of "neither" to a which-one offer, and how it is said.
    pub(super) const NEITHER: &str = "-";
    const NEITHER_NAMES: [&str; 10] = [
        "no", "ninguna", "ninguno", "ninguna de las dos", "ninguno de los dos", "no gracias",
        "neither", "none", "no thanks", "neither of them",
    ];

    /// How an offered name may be chosen: whole, or its title before a
    /// subtitle ("Alien" for "Alien, el octavo pasajero").
    fn choice_names(name: &str) -> Vec<String> {
        let mut out = vec![name.to_owned()];
        if let Some(head) = name.split([',', ':', '(']).next().map(str::trim)
            && !head.is_empty()
            && head != name
        {
            out.push(head.to_owned());
        }
        out
    }

    /// A second name is offered beside the first only when its popularity
    /// rank is within this factor of the first's: "Titanic" alone, not
    /// "Titanic" or "Titane".
    const SECOND: i64 = 10;

    /// Edits allowed between a typed name and a held one, by length: none
    /// for short names, where one edit is another name.
    fn tolerance(name: &str) -> usize {
        match talos_core::knowledge::key(name).chars().count() {
            0..=3 => 0,
            4..=7 => 1,
            _ => 2,
        }
    }

    /// A miss: unknown, said; and, when a close name the pack holds has
    /// what was asked, offered as a question: the most popular of the
    /// closest names, as written in the pack, yes or no; with the next one, which, when that is
    /// about as popular ([`SECOND`]). Never more than two, never answered
    /// unasked.
    #[allow(clippy::too_many_arguments)]
    fn suggest(
        cx: &mut Context<'_>,
        k: &Knowledge,
        lang: Lang,
        typed: &str,
        slot: &str,
        unknown_id: &'static str,
        offer: &Offer,
        has: impl Fn(&ConceptId) -> Result<bool, Error>,
    ) -> Result<SkillResult, Error> {
        let unknown = Message::new(unknown_id).var(slot, typed);
        let max = tolerance(typed);
        if !offer.allowed || max == 0 {
            return Ok(SkillResult::Unable(unknown));
        }
        // The closest names that have what was asked, most popular first.
        let mut best: Option<usize> = None;
        let mut close: Vec<(i64, String)> = Vec::new();
        let mut seen: Vec<ConceptId> = Vec::new();
        for reading in readings(typed).iter().filter(|r| !r.starts_with("el ")) {
            for (distance, rank, thing, name) in k.entities_near(reading, max)? {
                if best.is_some_and(|b| distance > b) || !has(&thing)? {
                    continue;
                }
                if best.is_none_or(|b| distance < b) {
                    best = Some(distance);
                    close.clear();
                    seen.clear();
                }
                // One name per thing ("The Shawshank Redemption" and
                // "Shawshank Redemption" are one film).
                if seen.contains(&thing) {
                    continue;
                }
                seen.push(thing.clone());
                // The name as written that was close ("Luis Gómez"), not
                // the thing's main name ("Luis Guzmán"): the answer that
                // takes it up gives that.
                let folded = talos_core::knowledge::key(&name);
                if !close
                    .iter()
                    .any(|(_, n)| talos_core::knowledge::key(n) == folded)
                {
                    close.push((rank, name));
                }
            }
        }
        close.sort();
        let offered: Vec<String> = match close.as_slice() {
            [] => Vec::new(),
            [(first, a), (second, b), ..] if *second < (first + 1) * SECOND => {
                vec![a.clone(), b.clone()]
            }
            [(_, a), ..] => vec![a.clone()],
        };
        let text = piece(cx, SKILL, lang, unknown_id, &[(slot, typed)]);
        let keep = |e: Expectation| match &offer.property {
            Some(p) => e.keeping("property", p.clone()),
            None => e,
        };
        Ok(match offered.as_slice() {
            [one] => SkillResult::Ask(
                keep(Expectation::confirm("confirm").keeping(slot, Value::Text(one.clone()))),
                Message::new("did_you_mean")
                    .var("unknown", text)
                    .var("suggestion", one.clone()),
            ),
            [a, b] => SkillResult::Ask(
                keep(Expectation::choice(
                    slot,
                    vec![
                        Choice::new(a.clone(), choice_names(a)),
                        Choice::new(b.clone(), choice_names(b)),
                        Choice::new(NEITHER, NEITHER_NAMES),
                    ],
                )),
                Message::new("did_you_mean_two")
                    .var("unknown", text)
                    .var("a", a.clone())
                    .var("b", b.clone()),
            ),
            _ => SkillResult::Unable(unknown),
        })
    }

    /// The reply for one property of one thing, when the thing has it.
    fn fact_reply(
        cx: &mut Context<'_>,
        k: &Knowledge,
        lang: Lang,
        thing: &ConceptId,
        property: &Property,
    ) -> Result<Option<SkillResult>, Error> {
        let (value, many) = if property.shape == Shape::Items {
            let things = k.entity_objects(thing, property.predicate)?;
            let found = names(k, &things, lang)?;
            if found.is_empty() {
                return Ok(None);
            }
            // Occupations and nationalities are listed bare ("arquitecto,
            // diseñador"); places and things take their article.
            let bare = matches!(property.name, "occupation" | "nationality");
            let found: Vec<String> = found
                .iter()
                .map(|n| {
                    if bare {
                        n.clone()
                    } else if lang == Lang::En && matches!(property.name, "mouth" | "body_of_water")
                    {
                        the(n)
                    } else {
                        with_article(n, lang)
                    }
                })
                .collect();
            let and = piece(cx, SKILL, lang, "word_and", &[]);
            (join(&found, &and), found.len() > 1)
        } else {
            let Some(raw) = k
                .entity_literals(thing, property.predicate)?
                .into_iter()
                .next()
            else {
                return Ok(None);
            };
            let Some(text) = written(cx, &raw, property.shape, lang) else {
                return Ok(None);
            };
            // The template ends the sentence: "a. C." keeps one point.
            (text.trim_end_matches('.').to_owned(), false)
        };
        let Some(name) = k.entity_name(thing, lang)? else {
            return Ok(None);
        };
        let place = if property.qualified {
            country_of(k, thing, &name, lang)?
                .map_or_default(|c| piece(cx, SKILL, lang, "p_where", &[("country", &c)]))
        } else {
            String::new()
        };
        let year: String = k
            .entities_version()
            .map_or_default(|v| v.chars().take(4).collect());
        let id: &'static str = match (property.name, many) {
            ("capital", true) => "capital_many",
            ("currency", true) => "currency_many",
            ("official_language", true) => "official_language_many",
            (name, _) => name,
        };
        // A river's name takes an article in Spanish even as a proper name
        // ("el Nilo"), which the questions about rivers need.
        let river = matches!(property.name, "length" | "mouth");
        let subject = match lang {
            Lang::Es if river && !name.chars().next().is_some_and(char::is_lowercase) => {
                format!("el {name}")
            }
            Lang::En if river => the(&name),
            _ => with_article(&name, lang),
        };
        let of_subject = of(&subject, lang);
        cx.report("subject", Value::Text(name.clone()));
        cx.remember_entity(talos_core::Entity {
            concept: thing.as_str().to_owned(),
            name: name.clone(),
            intent: property.intent.to_owned(),
            property: Some(property.name.to_owned()),
        });
        Ok(Some(SkillResult::Answer(
            Message::new(id)
                .var("subject", subject.clone())
                .var("Subject", capitalise(&subject))
                .var("of_subject", of_subject)
                .var("where", place)
                .var("value", value)
                .var("year", year),
        )))
    }

    /// The country of a place, to tell apart places that share a name; not
    /// for a country itself.
    fn country_of(
        k: &Knowledge,
        thing: &ConceptId,
        name: &str,
        lang: Lang,
    ) -> Result<Option<String>, Error> {
        let Some(country) = k.entity_objects(thing, "country")?.into_iter().next() else {
            return Ok(None);
        };
        if country == *thing {
            return Ok(None);
        }
        Ok(k.entity_name(&country, lang)?.filter(|c| c != name))
    }

    /// Spanish names that start with a common noun take an article
    /// ("el mar Mediterráneo", "la provincia de Málaga", "el catalán");
    /// proper names and every English name are left as they are.
    pub(super) fn with_article(name: &str, lang: Lang) -> String {
        const FEMININE: &[&str] = &[
            "bahía", "laguna", "ría", "isla", "cordillera", "sierra", "península", "ciudad",
            "provincia", "comunidad", "región", "plata", "república", "mancomunidad", "costa",
            "libra", "rupia", "corona", "lira", "peseta", "lengua",
        ];
        let starts_lower = name.chars().next().is_some_and(char::is_lowercase);
        if lang != Lang::Es || !starts_lower {
            return name.to_owned();
        }
        let first = name.split_whitespace().next().unwrap_or("");
        let article = if FEMININE.contains(&first) { "la" } else { "el" };
        format!("{article} {name}")
    }

    /// "the" before an English river or sea ("the Danube", "the Black Sea"),
    /// unless it has one.
    fn the(name: &str) -> String {
        if name.to_lowercase().starts_with("the ") {
            name.to_owned()
        } else {
            format!("the {name}")
        }
    }

    /// "de" before a Spanish name, contracted with "el": "del oro", "de la
    /// plata", "de Francia"; English "of" is in the templates.
    fn of(subject: &str, lang: Lang) -> String {
        match lang {
            Lang::Es => subject
                .strip_prefix("el ")
                .map_or_else(|| format!("de {subject}"), |rest| format!("del {rest}")),
            Lang::En => subject.to_owned(),
        }
    }

    /// The year of a date, before year 1 as negative.
    fn year_of(date: &str) -> Option<String> {
        let (minus, rest) = date.strip_prefix('-').map_or((false, date), |r| (true, r));
        let year: i64 = rest.split('-').next()?.parse().ok()?;
        Some(if minus {
            format!("-{year}")
        } else {
            year.to_string()
        })
    }

    /// A value as the conversation's language writes it.
    fn written(cx: &Context<'_>, raw: &str, shape: Shape, lang: Lang) -> Option<String> {
        let number = || raw.parse::<f64>().ok();
        match shape {
            // "47.0" is 47: a whole number is written whole.
            Shape::Text => Some(
                raw.parse::<f64>()
                    .ok()
                    .filter(|n| n.fract() == 0.0 && raw.contains('.'))
                    .map_or_else(|| raw.to_owned(), |n| format!("{n:.0}")),
            ),
            Shape::Count => number().map(|n| grouped(n, 0, lang)),
            Shape::Area => number().map(|m2| {
                let km2 = m2 / 1e6;
                grouped(km2, if km2 >= 100.0 { 0 } else { 2 }, lang)
            }),
            Shape::Length => number().map(|m| {
                let km = m / 1e3;
                grouped(km, usize::from(km < 100.0), lang)
            }),
            Shape::Elevation => number().map(|m| grouped(m, 0, lang)),
            Shape::Date => date(cx, raw, lang),
            Shape::Items => None,
        }
    }

    /// A number with the language's separators, at most `decimals`
    /// decimals, trailing zeros dropped.
    pub(super) fn grouped(n: f64, decimals: usize, lang: Lang) -> String {
        let (thousands, point) = match lang {
            Lang::Es => ('.', ','),
            Lang::En => (',', '.'),
        };
        let text = format!("{:.*}", decimals, n.abs());
        let (int, frac) = text.split_once('.').unwrap_or((&text, ""));
        let frac = frac.trim_end_matches('0');
        let mut out = String::new();
        for (i, c) in int.chars().enumerate() {
            if i > 0 && (int.len() - i) % 3 == 0 && int.len() > 4 {
                out.push(thousands);
            }
            out.push(c);
        }
        if !frac.is_empty() {
            out.push(point);
            out.push_str(frac);
        }
        if n < 0.0 {
            out.insert(0, '-');
        }
        out
    }

    /// A date: the whole of it, or the year alone when the day is 1
    /// January (how Wikidata stores a year); "a. C." / "BC" before year 1.
    fn date(cx: &Context<'_>, raw: &str, lang: Lang) -> Option<String> {
        const ES: [&str; 12] = [
            "enero",
            "febrero",
            "marzo",
            "abril",
            "mayo",
            "junio",
            "julio",
            "agosto",
            "septiembre",
            "octubre",
            "noviembre",
            "diciembre",
        ];
        const EN: [&str; 12] = [
            "January",
            "February",
            "March",
            "April",
            "May",
            "June",
            "July",
            "August",
            "September",
            "October",
            "November",
            "December",
        ];
        let (bc, rest) = raw.strip_prefix('-').map_or((false, raw), |r| (true, r));
        let mut parts = rest.get(..10)?.split('-');
        let year: i64 = parts.next()?.parse().ok()?;
        let month: usize = parts.next()?.parse().ok()?;
        let day: u32 = parts.next()?.parse().ok()?;
        // Wikidata's RDF numbers years as astronomers do: year 0 is 1 BC,
        // so -0383 is 384 BC.
        if bc {
            let y = (year + 1).to_string();
            return Some(piece(cx, SKILL, lang, "p_bc", &[("year", &y)]));
        }
        let y = year.to_string();
        if (month, day) == (1, 1) || !(1..=12).contains(&month) {
            return Some(piece(cx, SKILL, lang, "p_year_only", &[("year", &y)]));
        }
        let months = if lang == Lang::Es { ES } else { EN };
        Some(piece(
            cx,
            SKILL,
            lang,
            "p_day",
            &[
                ("day", &day.to_string()),
                ("month", months[month - 1]),
                ("year", &y),
            ],
        ))
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn names_are_read_with_and_without_what_leads_them() {
            assert_eq!(readings("Quijote"), ["Quijote", "el Quijote"]);
            assert_eq!(readings("The Hobbit"), ["The Hobbit", "Hobbit"]);
            assert_eq!(readings("el río Ebro"), ["el río Ebro", "río Ebro", "Ebro"]);
        }

        #[test]
        fn a_title_loses_its_note() {
            assert_eq!(bare_title("Mariana Pineda (obra de teatro)"), "Mariana Pineda");
            assert_eq!(bare_title("Yo, Robot"), "Yo, Robot");
        }

        #[test]
        fn numbers_and_articles() {
            assert_eq!(grouped(14_264_798.0, 0, Lang::Es), "14.264.798");
            assert_eq!(grouped(14_264_798.0, 0, Lang::En), "14,264,798");
            assert_eq!(grouped(1234.0, 0, Lang::Es), "1234");
            assert_eq!(grouped(468.4, 2, Lang::Es), "468,4");
            assert_eq!(with_article("mar Mediterráneo", Lang::Es), "el mar Mediterráneo");
            assert_eq!(
                with_article("provincia de Málaga", Lang::Es),
                "la provincia de Málaga"
            );
            assert_eq!(with_article("Francia", Lang::Es), "Francia");
            assert_eq!(of("el oro", Lang::Es), "del oro");
            assert_eq!(of("la plata", Lang::Es), "de la plata");
            assert_eq!(year_of("-0384-01-01T00:00:00Z").as_deref(), Some("-384"));
        }
    }
}

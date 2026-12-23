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
    "which_one",
    "p_option",
    "p_named",
    "inverse_currency",
    "inverse_official_language",
    "inverse_mouth",
    "inverse_symbol",
    "inverse_atomic_number",
    "unknown_inverse_currency",
    "unknown_inverse_official_language",
    "unknown_inverse_mouth",
    "unknown_inverse_symbol",
    "unknown_inverse_atomic_number",
    "ask_object",
    "p_more",
    "compare_population",
    "compare_area",
    "compare_elevation",
    "compare_length",
    "compare_born_on",
    "compare_born_later",
    "compare_same",
    "compare_same_born",
    "compare_unknown",
    "ask_compare",
    "p_population",
    "p_area",
    "p_length",
    "p_elevation",
    "p_born",
    "density",
    "age_alive",
    "age_dead",
    "age_work",
    "age_work_new",
    "since_death",
    "since_death_new",
    "p_years",
    "p_years_one",
    "p_years_about",
    "p_about",
    "director_same",
    "author_same",
    "p_from_years",
    "d_occupation",
    "d_nationality",
    "d_film",
    "d_work",
    "d_element",
    "d_language",
    "d_country",
    "d_country_bare",
    "d_capital",
    "d_population",
    "d_river",
    "d_river_bare",
    "d_length",
    "d_mouth",
    "d_place",
    "chained",
    "c_capital",
    "c_country",
    "c_nationality",
    "c_continent",
    "c_directed_by",
    "c_written_by",
    "c_born_in",
    "c_died_in",
    "c_currency",
    "c_official_language",
    "ask_place",
    "list_count",
    "list_full",
    "list_more",
    "list_some_m",
    "list_some_f",
    "list_none",
    "list_uncounted",
    "rank",
    "rank_none",
    "r_world",
    "r_in",
    "rf_population",
    "rf_area",
    "rf_length",
    "k_country",
    "k_country_one",
    "k_river",
    "k_island",
    "k_city",
    "k_division",
    "r_country_population_most",
    "r_country_population_least",
    "r_country_area_most",
    "r_country_area_least",
    "r_city_population_most",
    "r_island_area_most",
    "r_island_area_least",
    "r_island_population_most",
    "r_island_population_least",
    "r_river_length_most",
    "r_river_length_least",
    "nth_m_2",
    "nth_m_3",
    "nth_m_4",
    "nth_m_5",
    "nth_m_6",
    "nth_m_7",
    "nth_m_8",
    "nth_m_9",
    "nth_m_10",
    "nth_f_2",
    "nth_f_3",
    "nth_f_4",
    "nth_f_5",
    "nth_f_6",
    "nth_f_7",
    "nth_f_8",
    "nth_f_9",
    "nth_f_10",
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
            "entities.inverse" => inverse(cx, call),
            "entities.compare" => compare(cx, call),
            "entities.list" => list(cx, call),
            "entities.rank" => rank(cx, call),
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
fn inverse(_cx: &mut Context<'_>, call: &Call<'_>) -> SkillResult {
    // «¿dónde se habla X?» may be about anything: another skill's, if any.
    if call.slots.contains_key("loose") {
        return SkillResult::Decline;
    }
    SkillResult::Unable(talos_core::Message::new("no_pack"))
}

#[cfg(not(feature = "knowledge"))]
fn compare(_cx: &mut Context<'_>, _call: &Call<'_>) -> SkillResult {
    // «¿qué es más grande, un elefante o una ballena?» is not about the
    // pack's things: another skill's, if any.
    SkillResult::Decline
}

#[cfg(not(feature = "knowledge"))]
fn list(_cx: &mut Context<'_>, _call: &Call<'_>) -> SkillResult {
    SkillResult::Unable(talos_core::Message::new("no_pack"))
}

#[cfg(not(feature = "knowledge"))]
fn rank(_cx: &mut Context<'_>, _call: &Call<'_>) -> SkillResult {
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
        // «¿y quién la dirigió?»: a thing of the last answer, if recent.
        if !cx.guessed() {
            let property = call.slots.get("property");
            let has = |k: &imp::Knowledge, thing: &imp::ConceptId| imp::has_people(k, thing, wanted);
            match imp::follow(cx, call.lang, "work", property, has) {
                Ok(imp::Followed::Thing(thing)) => {
                    return imp::answer_work_of(cx, call.lang, &thing, wanted).unwrap_or_else(
                        |e| SkillResult::Fail(talos_core::SkillError(e.to_string())),
                    );
                }
                Ok(imp::Followed::Ask(ask)) => return ask,
                Ok(imp::Followed::Nothing) => {}
                Err(e) => return SkillResult::Fail(talos_core::SkillError(e.to_string())),
            }
        }
        return SkillResult::Ask(Expectation::slot("work"), Message::new("ask_work"));
    };
    // The answer to "did you mean?": no is the end of it; yes asks again
    // with the offered name, and offers nothing a second time.
    let confirmed = call.slots.get("confirm").and_then(talos_core::Value::as_confirm);
    if confirmed == Some(false) || title == imp::NEITHER {
        return SkillResult::Answer(Message::new("suggestion_declined"));
    }
    // The answer to "which one?": the thing chosen.
    if let Some(thing) = imp::chosen(&title, "entities.work") {
        return imp::answer_work_of(cx, call.lang, &thing, wanted)
            .unwrap_or_else(|e| SkillResult::Fail(talos_core::SkillError(e.to_string())));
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
/// The tail of an age question with no name in it, captured as the
/// subject by the pattern that expects one («¿cuántos años tenía al
/// morir?», "how old was she when she died?" without the pronoun).
fn is_age_tail(subject: &str) -> bool {
    matches!(
        talos_core::knowledge::key(subject).as_str(),
        "al morir"
            | "cuando murio"
            | "cuando fallecio"
            | "when he died"
            | "when she died"
            | "when they died"
    )
}

#[cfg(feature = "knowledge")]
/// The named slot, unless it only points back («he», «ella»).
fn named<'a>(slots: &'a talos_core::Slots, slot: &str) -> Option<&'a str> {
    crate::dict::text(slots, slot)
        .filter(|text| !POINTERS.contains(&text.trim().to_lowercase().as_str()))
}

/// «países de África», «¿cuántos países hay en Asia?», "rivers of Spain"
/// (docs/spec/entities.md, lists and superlatives).
#[cfg(feature = "knowledge")]
fn list(cx: &mut Context<'_>, call: &Call<'_>) -> SkillResult {
    use talos_core::{Expectation, Message};

    use crate::dict::text;

    let Some(kind) = text(call.slots, "kind").and_then(imp::Kind::parse) else {
        return SkillResult::Decline;
    };
    let Some(place) = named(call.slots, "place").map(crate::dict::unquote) else {
        return SkillResult::Ask(Expectation::slot("place"), Message::new("ask_place"));
    };
    // «países de habla alemana» is `entities.inverse`'s.
    let keyed = talos_core::knowledge::key(&place);
    if keyed.starts_with("habla ") || keyed.starts_with("que ") {
        return SkillResult::Decline;
    }
    let count = text(call.slots, "count").is_some();
    imp::answer_list(cx, call.lang, kind, &place, count, "place")
        .unwrap_or_else(|e| SkillResult::Fail(talos_core::SkillError(e.to_string())))
}

/// «el país más poblado de África», «el segundo río más largo de Europa»,
/// "the longest river in the world".
#[cfg(feature = "knowledge")]
fn rank(cx: &mut Context<'_>, call: &Call<'_>) -> SkillResult {
    use crate::dict::text;

    if text(call.slots, "follow").is_some() {
        return rank_step(cx, call);
    }
    let (Some(kind), Some(figure)) = (
        text(call.slots, "kind").and_then(imp::Kind::parse),
        text(call.slots, "property").and_then(imp::Figure::parse),
    ) else {
        return SkillResult::Decline;
    };
    let place = named(call.slots, "place").map(crate::dict::unquote);
    let ranking = imp::Ranking {
        kind,
        figure,
        least: text(call.slots, "order") == Some("least"),
        nth: text(call.slots, "nth").and_then(imp::ordinal).unwrap_or(1),
        place: place.filter(|p| !imp::is_world(p)),
    };
    imp::answer_rank(cx, call.lang, &ranking, "place")
        .unwrap_or_else(|e| SkillResult::Fail(talos_core::SkillError(e.to_string())))
}

/// «¿y el segundo?», «¿y el menos poblado?», "and the smallest?": the last
/// ranking, a step down it or by another figure (docs/spec/entities.md,
/// follow-ups over lists and rankings). Not entities' without one.
#[cfg(feature = "knowledge")]
fn rank_step(cx: &mut Context<'_>, call: &Call<'_>) -> SkillResult {
    use crate::dict::text;

    let Some(mut ranking) = imp::last_ranking(cx) else {
        return SkillResult::Decline;
    };
    ranking.nth = match text(call.slots, "nth") {
        Some(word) if imp::is_next(word) => ranking.nth + 1,
        Some(word) => imp::ordinal(word).unwrap_or(1),
        None => 1,
    };
    if let Some(order) = text(call.slots, "order") {
        ranking.least = order == "least";
    }
    if let Some(property) = text(call.slots, "property") {
        let figure = match property {
            "size" => imp::Figure::size_of(ranking.kind),
            other => imp::Figure::parse(other),
        };
        let Some(figure) = figure else {
            return SkillResult::Decline;
        };
        ranking.figure = figure;
    }
    if let Some(place) = named(call.slots, "place").map(crate::dict::unquote) {
        ranking.place = Some(place).filter(|p| !imp::is_world(p));
    }
    // «¿y el más largo?» after countries: no figure the pack ranks them by.
    if !ranking.figure.ranks(ranking.kind, ranking.least) || ranking.nth > imp::DEEPEST {
        return SkillResult::Decline;
    }
    imp::answer_rank(cx, call.lang, &ranking, "place")
        .unwrap_or_else(|e| SkillResult::Fail(talos_core::SkillError(e.to_string())))
}

/// «¿y en Asia?», «¿y de Europa?», "what about in Africa?": the last list
/// or ranking about another place, from the first in it. `None` when the
/// last answer was neither.
#[cfg(feature = "knowledge")]
fn swap_place(cx: &mut Context<'_>, call: &Call<'_>) -> Option<SkillResult> {
    use crate::dict::text;

    let place = text(call.slots, "subject").map(crate::dict::unquote)?;
    let world = imp::is_world(&place);
    if let Some(mut ranking) = imp::last_ranking(cx) {
        if !world && !imp::held(cx, &place) {
            return Some(SkillResult::Decline);
        }
        ranking.nth = 1;
        ranking.place = (!world).then_some(place);
        return Some(
            imp::answer_rank(cx, call.lang, &ranking, "subject")
                .unwrap_or_else(|e| SkillResult::Fail(talos_core::SkillError(e.to_string()))),
        );
    }
    let listing = imp::last_listing(cx)?;
    if world || !imp::held(cx, &place) {
        return Some(SkillResult::Decline);
    }
    Some(
        imp::answer_list(cx, call.lang, listing.kind, &place, listing.count, "subject")
            .unwrap_or_else(|e| SkillResult::Fail(talos_core::SkillError(e.to_string()))),
    )
}

#[cfg(feature = "knowledge")]
fn works(cx: &mut Context<'_>, call: &Call<'_>) -> SkillResult {
    use talos_core::{Expectation, Message};

    use crate::dict::text;

    let followed: &[bool] = match text(call.slots, "property") {
        Some("author") => &[true],
        Some("director") => &[false],
        _ => &[true, false],
    };
    let Some(person) = text(call.slots, "person").map(crate::dict::unquote) else {
        // «¿qué más ha dirigido?»: a person of the last answer, if recent.
        if !cx.guessed()
            && let Some(result) = works_of_last(cx, call, followed)
        {
            return result;
        }
        return SkillResult::Ask(Expectation::slot("person"), Message::new("ask_person"));
    };
    // The answer to "which one?": the person chosen.
    if let Some(thing) = imp::chosen(&person, "entities.works") {
        return imp::answer_works_of(cx, call.lang, &thing, followed)
            .unwrap_or_else(|e| SkillResult::Fail(talos_core::SkillError(e.to_string())));
    }
    if PRONOUNS.contains(&person.to_lowercase().as_str()) {
        // "what else did he direct?" about a person of the last answer;
        // "what did you write?" is not this skill's.
        let me = ["you", "i", "we", "me", "tu", "tú", "usted", "yo"];
        if !me.contains(&person.to_lowercase().as_str())
            && let Some(result) = works_of_last(cx, call, followed)
        {
            return result;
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
    // «¿qué otras películas dirigió el director de Alien?»
    if confirmed.is_none() && !imp::held(cx, &person) {
        match imp::answer_chain(cx, call.lang, &person, imp::Asked::Works(followed)) {
            Ok(Some(result)) => return result,
            Ok(None) => {}
            Err(e) => return SkillResult::Fail(talos_core::SkillError(e.to_string())),
        }
    }
    let loose = text(call.slots, "loose").is_some();
    imp::answer_works(cx, call.lang, &person, wanted, loose, &offer)
        .unwrap_or_else(|e| SkillResult::Fail(talos_core::SkillError(e.to_string())))
}

/// «¿qué más ha escrito?»: the works of a person the last answer named;
/// `None` when it named nothing (or too long ago).
#[cfg(feature = "knowledge")]
fn works_of_last(cx: &mut Context<'_>, call: &Call<'_>, wanted: &[bool]) -> Option<SkillResult> {
    let property = call.slots.get("property");
    let has = |k: &imp::Knowledge, thing: &imp::ConceptId| imp::has_works(k, thing, wanted);
    Some(match imp::follow(cx, call.lang, "person", property, has) {
        Ok(imp::Followed::Thing(thing)) => imp::answer_works_of(cx, call.lang, &thing, wanted)
            .unwrap_or_else(|e| SkillResult::Fail(talos_core::SkillError(e.to_string()))),
        Ok(imp::Followed::Ask(ask)) => ask,
        Ok(imp::Followed::Nothing) => return None,
        Err(e) => SkillResult::Fail(talos_core::SkillError(e.to_string())),
    })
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
    // «¿cuántos años tenía al morir?»: the age pattern with a subject
    // captures the tail itself («al morir») when no name is given. That
    // is a follow-up, not a name.
    let subject = named(call.slots, "subject")
        .map(crate::dict::unquote)
        .filter(|s| !is_age_tail(s));
    let Some(subject) = subject else {
        // «¿y cuántos habitantes tiene?»: a thing of the last answer, if
        // recent; else asked, as before.
        if !cx.guessed() {
            let property = call.slots.get("property");
            // «¿de qué año es?»: a work's year, not a person's age.
            let year = text(call.slots, "year").is_some();
            let has = |k: &imp::Knowledge, thing: &imp::ConceptId| {
                if year {
                    imp::has_published(k, thing)
                } else {
                    imp::has_any(k, thing, &wanted)
                }
            };
            match imp::follow(cx, call.lang, "subject", property, has) {
                Ok(imp::Followed::Thing(thing)) => {
                    return imp::answer_fact_of(cx, call.lang, &thing, &wanted).unwrap_or_else(
                        |e| SkillResult::Fail(talos_core::SkillError(e.to_string())),
                    );
                }
                Ok(imp::Followed::Ask(ask)) => return ask,
                Ok(imp::Followed::Nothing) => {}
                Err(e) => return SkillResult::Fail(talos_core::SkillError(e.to_string())),
            }
        }
        return SkillResult::Ask(Expectation::slot("subject"), Message::new("ask_subject"));
    };
    let confirmed = call.slots.get("confirm").and_then(talos_core::Value::as_confirm);
    if confirmed == Some(false) || subject == imp::NEITHER {
        return SkillResult::Answer(Message::new("suggestion_declined"));
    }
    // The answer to "which one?": the thing chosen.
    if let Some(thing) = imp::chosen(&subject, call.intent.as_str()) {
        return imp::answer_fact_of(cx, call.lang, &thing, &wanted)
            .unwrap_or_else(|e| SkillResult::Fail(talos_core::SkillError(e.to_string())));
    }
    // «la capital de Francia»: a chain of links to the thing asked about
    // (docs/spec/entities.md, chained questions).
    if confirmed.is_none() && !imp::held(cx, &subject) {
        match imp::answer_chain(cx, call.lang, &subject, imp::Asked::Fact(&wanted)) {
            Ok(Some(result)) => return result,
            Ok(None) => {}
            Err(e) => return SkillResult::Fail(talos_core::SkillError(e.to_string())),
        }
    }
    // An age or a density of a name the pack does not hold («¿cuántos años
    // tiene tu madre?») is not this skill's: declined, not "unknown".
    // Without a pack nothing can be told apart: the reply says so.
    if confirmed.is_none()
        && !wanted.is_empty()
        && wanted.iter().all(|p| matches!(p.name, "age" | "density"))
        && imp::has_pack(cx)
        && !imp::held(cx, &subject)
    {
        return SkillResult::Decline;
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

    let follow = text(call.slots, "follow")?;
    // The answer to the "which one?" a swap asked: not a swap any more.
    if text(call.slots, "subject").is_some_and(|s| imp::chosen(s, "").is_some()) {
        return None;
    }
    if let Some(result) = swap_place(cx, call) {
        return Some(result);
    }
    // «¿y en Londres?» swaps only a list's or a ranking's place.
    if follow == "scope" {
        return Some(SkillResult::Decline);
    }
    // The thing the last question asked about: a thing only named (the
    // capital answered, a thing a Wikipedia question named) has no
    // question to ask again.
    let Some(last) = cx
        .conversation()
        .last_entities()
        .iter()
        .find(|thing| thing.property.is_some())
        .cloned()
    else {
        return Some(SkillResult::Decline);
    };
    // A list's or a ranking's question is no fact to ask again.
    if matches!(last.intent.as_str(), "entities.list" | "entities.rank") {
        return Some(SkillResult::Decline);
    }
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

/// «¿qué países usan el euro?», «¿qué elemento tiene el símbolo Fe?»: the
/// things whose claim points at the thing named (docs/spec/entities.md,
/// entities.inverse).
#[cfg(feature = "knowledge")]
fn inverse(cx: &mut Context<'_>, call: &Call<'_>) -> SkillResult {
    use talos_core::{Expectation, Message};

    use crate::dict::text;

    let Some(property) = text(call.slots, "property").and_then(imp::inverse_property) else {
        // A classifier's guess says neither what is asked nor about what.
        return SkillResult::Decline;
    };
    let Some(object) = named(call.slots, "object").map(crate::dict::unquote) else {
        return SkillResult::Ask(Expectation::slot("object"), Message::new("ask_object"));
    };
    let loose = text(call.slots, "loose").is_some();
    imp::answer_inverse(cx, call.lang, &object, property, loose)
        .unwrap_or_else(|e| SkillResult::Fail(talos_core::SkillError(e.to_string())))
}

/// «¿qué tiene más habitantes, Lyon o Córdoba?»: one figure of two things
/// (docs/spec/entities.md, entities.compare).
#[cfg(feature = "knowledge")]
fn compare(cx: &mut Context<'_>, call: &Call<'_>) -> SkillResult {
    use talos_core::{Expectation, Message};

    use crate::dict::text;

    let Some(property) = text(call.slots, "property").and_then(imp::compare_property) else {
        return SkillResult::Decline;
    };
    let (Some(a), Some(b)) = (
        named(call.slots, "a").map(crate::dict::unquote),
        named(call.slots, "b").map(crate::dict::unquote),
    ) else {
        return SkillResult::Ask(Expectation::slot("b"), Message::new("ask_compare"));
    };
    let later = text(call.slots, "order") == Some("later");
    imp::answer_compare(cx, call.lang, &a, &b, property, later)
        .unwrap_or_else(|e| SkillResult::Fail(talos_core::SkillError(e.to_string())))
}

/// Remembers, for follow-ups, the things of the entities pack another
/// skill's answer named: the page's Wikidata item (`item`, "Q2807"), then
/// the names the question's text holds («el alcalde de Madrid»: Madrid),
/// the most popular thing of each. Nothing without an entities pack.
#[cfg(feature = "knowledge")]
pub(crate) fn remember_named(cx: &mut Context<'_>, lang: talos_core::Lang, item: Option<&str>, text: &str) {
    // A miss or an unreadable pack loses only the follow-up.
    let _ = imp::remember_named(cx, lang, item, text);
}

/// What the entities pack holds about the thing a name names, as a record
/// for `wikipedia` when Wikipedia cannot answer (docs/spec/entities.md,
/// "Without Wikipedia"); `None` when the pack is missing or holds nothing
/// to say. The thing is remembered for follow-ups.
#[cfg(feature = "knowledge")]
pub(crate) fn record_named(cx: &mut Context<'_>, lang: talos_core::Lang, name: &str) -> Option<String> {
    imp::record_named(cx, lang, name).ok().flatten()
}

/// [`record_named`] for a thing already known by its concept (the one the
/// last answer named).
#[cfg(feature = "knowledge")]
pub(crate) fn record_of(cx: &mut Context<'_>, lang: talos_core::Lang, concept: &str) -> Option<String> {
    imp::record_of(cx, lang, &imp::ConceptId::new(concept.to_owned()))
        .ok()
        .flatten()
}

/// Whether a thing of the pack is a person (it has a date of birth or an
/// occupation): what «¿y quién es?» prefers among the things last named.
#[cfg(feature = "knowledge")]
pub(crate) fn is_person(cx: &Context<'_>, concept: &str) -> bool {
    imp::is_person(cx, &imp::ConceptId::new(concept.to_owned()))
}

#[cfg(not(feature = "knowledge"))]
pub(crate) fn is_person(_cx: &Context<'_>, _concept: &str) -> bool {
    false
}

#[cfg(not(feature = "knowledge"))]
pub(crate) fn record_named(_cx: &mut Context<'_>, _lang: talos_core::Lang, _name: &str) -> Option<String> {
    None
}

#[cfg(not(feature = "knowledge"))]
pub(crate) fn record_of(_cx: &mut Context<'_>, _lang: talos_core::Lang, _concept: &str) -> Option<String> {
    None
}

#[cfg(not(feature = "knowledge"))]
pub(crate) fn remember_named(
    _cx: &mut Context<'_>,
    _lang: talos_core::Lang,
    _item: Option<&str>,
    _text: &str,
) {
}

#[cfg(feature = "knowledge")]
mod imp {
    pub(super) use talos_core::knowledge::{ConceptId, Knowledge};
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
        /// Computed (v0.9): a person's age from their dates, or the years
        /// since a work came out.
        Age,
        /// Computed (v0.9): the population over the area, per km².
        Density,
        /// Computed: the years since a person died.
        Since,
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
        prop("density", "entities.figure", "population", Shape::Density, true),
        prop("born_on", "entities.life", "born_on", Shape::Date, false),
        prop("born_in", "entities.life", "born_in", Shape::Items, false),
        prop("died_on", "entities.life", "died_on", Shape::Date, false),
        prop("died_in", "entities.life", "died_in", Shape::Items, false),
        prop("nationality", "entities.life", "nationality", Shape::Items, false),
        prop("occupation", "entities.life", "occupation", Shape::Items, false),
        prop("age", "entities.life", "born_on", Shape::Age, false),
        prop("since_death", "entities.life", "died_on", Shape::Since, false),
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
        let found = candidates(k, title, &has)?;
        if let Some(same) = same_people(cx, k, lang, title, &found, wanted)? {
            return Ok(same);
        }
        if let Some(ask) = which_one(cx, k, lang, "work", &found, offer.property.as_ref())? {
            return Ok(ask);
        }
        for (_, thing) in &found {
            for &author in wanted {
                let predicate = if author { "written_by" } else { "directed_by" };
                let people = k.entity_objects(thing, predicate)?;
                if !people.is_empty() {
                    return work_reply(cx, k, lang, thing, &people, author);
                }
            }
        }
        // Not held, or held without what was asked: said, not guessed.
        let id = match wanted {
            [false] => "unknown_director",
            [true] => "unknown_author",
            _ => "unknown_work",
        };
        suggest(cx, k, lang, title, "work", id, offer, has)
    }

    /// Whether an entities pack is attached.
    pub(super) fn has_pack(cx: &Context<'_>) -> bool {
        store(cx).is_some()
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

    /// What a question that names no subject refers to
    /// (docs/spec/entities.md, follow-ups).
    pub(super) enum Followed {
        /// The thing it is about.
        Thing(talos_core::Entity),
        /// "Which one?", between two things that have what is asked.
        Ask(SkillResult),
        /// Nothing remembered, or too long ago.
        Nothing,
    }

    /// Among the things the last answer named, the one that has what is
    /// asked (`has`); when several do, "which one?" between the first two
    /// (the thing asked about first), its answer brought back in `slot` as
    /// the chosen thing ([`chosen`]), the asked property kept; when none
    /// does, the first, whose reply says it lacks it.
    pub(super) fn follow(
        cx: &mut Context<'_>,
        lang: Lang,
        slot: &str,
        property: Option<&Value>,
        has: impl Fn(&Knowledge, &ConceptId) -> Result<bool, Error>,
    ) -> Result<Followed, Error> {
        let things = cx.conversation().last_entities().to_vec();
        let Some(first) = things.first().cloned() else {
            return Ok(Followed::Nothing);
        };
        let Some(k) = store(cx) else {
            return Ok(Followed::Thing(first));
        };
        let mut holding = Vec::new();
        for thing in things {
            if has(k, &ConceptId::new(thing.concept.clone()))? {
                holding.push(thing);
            }
        }
        let (a, b) = match holding.as_slice() {
            [] => return Ok(Followed::Thing(first)),
            [one] => return Ok(Followed::Thing(one.clone())),
            [a, b, ..] => (a, b),
        };
        let name = |thing: &talos_core::Entity| -> Result<String, Error> {
            Ok(k.entity_name(&ConceptId::new(thing.concept.clone()), lang)?
                .unwrap_or_else(|| thing.name.clone()))
        };
        let (name_a, name_b) = (name(a)?, name(b)?);
        let option = |cx: &Context<'_>, name: &str| piece(cx, SKILL, lang, "p_named", &[("name", name)]);
        let text_a = option(cx, &name_a);
        let text_b = option(cx, &name_b);
        let mut expectation = Expectation::choice(
            slot,
            vec![
                Choice::new(a.concept.as_str(), choice_names(&name_a)),
                Choice::new(b.concept.as_str(), choice_names(&name_b)),
                Choice::new(NEITHER, NEITHER_NAMES),
            ],
        );
        if let Some(p) = property {
            expectation = expectation.keeping("property", p.clone());
        }
        Ok(Followed::Ask(SkillResult::Ask(
            expectation,
            Message::new("which_one").var("a", text_a).var("b", text_b),
        )))
    }

    /// Whether a thing has any of the properties asked.
    /// Whether a thing is a work with a year («¿de qué año es?» after a
    /// director: the film, not the person, though both have an age).
    pub(super) fn has_published(k: &Knowledge, thing: &ConceptId) -> Result<bool, Error> {
        Ok(!k.entity_literals(thing, "published")?.is_empty())
    }

    pub(super) fn has_any(
        k: &Knowledge,
        thing: &ConceptId,
        wanted: &[&Property],
    ) -> Result<bool, Error> {
        for property in wanted {
            if holds(k, thing, property)? {
                return Ok(true);
            }
        }
        Ok(false)
    }

    /// Whether a work has an author (`true`) or a director (`false`) of
    /// those asked.
    pub(super) fn has_people(k: &Knowledge, thing: &ConceptId, wanted: &[bool]) -> Result<bool, Error> {
        for &author in wanted {
            let predicate = if author { "written_by" } else { "directed_by" };
            if !k.entity_objects(thing, predicate)?.is_empty() {
                return Ok(true);
            }
        }
        Ok(false)
    }

    /// Whether a person wrote (`true`) or directed (`false`) works of
    /// those asked.
    pub(super) fn has_works(k: &Knowledge, thing: &ConceptId, wanted: &[bool]) -> Result<bool, Error> {
        for &author in wanted {
            let predicate = if author { "written_by" } else { "directed_by" };
            if !k.entity_subjects(thing, predicate)?.is_empty() {
                return Ok(true);
            }
        }
        Ok(false)
    }

    /// Words a name is not taken to start or end with when looked for in a
    /// question («el alcalde de Madrid» holds «Madrid», not «de Madrid»).
    const JOINERS: &[&str] = &[
        "el", "la", "los", "las", "lo", "un", "una", "unos", "unas", "de", "del", "al", "a",
        "en", "y", "e", "o", "u", "con", "por", "para", "sobre", "que", "the", "an", "of",
        "in", "on", "and", "or", "for", "to", "at", "by", "with", "from", "about",
    ];

    /// The longest span of words looked up as a name.
    const SPAN: usize = 6;

    /// How many words of a question are looked at (a bound on lookups).
    const WORDS: usize = 16;

    /// How many things the names in one question may leave.
    const NAMED: usize = 3;

    /// The things the names in a text name, longest names first, the most
    /// popular thing of each; words already part of a name found are not
    /// looked at again.
    fn mentioned(k: &Knowledge, text: &str) -> Result<Vec<ConceptId>, Error> {
        let words: Vec<&str> = text
            .split_whitespace()
            .map(|w| w.trim_matches(|c: char| !c.is_alphanumeric()))
            .filter(|w| !w.is_empty())
            .take(WORDS)
            .collect();
        let joiner = |w: &str| JOINERS.contains(&talos_core::knowledge::key(w).as_str());
        let mut taken = vec![false; words.len()];
        let mut found: Vec<(usize, ConceptId)> = Vec::new();
        for len in (1..=SPAN.min(words.len())).rev() {
            for start in 0..=words.len() - len {
                let span = &words[start..start + len];
                if taken[start..start + len].iter().any(|t| *t)
                    || joiner(span[0])
                    || joiner(span[len - 1])
                    || talos_core::knowledge::key(&span.join(" ")).chars().count() < 3
                {
                    continue;
                }
                if let Some((_, thing)) = k.entities_named_ranked(&span.join(" "))?.into_iter().next() {
                    taken[start..start + len].iter_mut().for_each(|t| *t = true);
                    if !found.iter().any(|(_, c)| *c == thing) {
                        found.push((start, thing));
                    }
                }
            }
        }
        // In the order the question says them.
        found.sort_by_key(|(start, _)| *start);
        Ok(found.into_iter().map(|(_, thing)| thing).take(NAMED).collect())
    }

    pub(super) fn remember_named(
        cx: &mut Context<'_>,
        lang: Lang,
        item: Option<&str>,
        text: &str,
    ) -> Result<(), Error> {
        let Some(k) = store(cx) else {
            return Ok(());
        };
        let mut things: Vec<ConceptId> = item
            .filter(|q| q.starts_with('Q') && q[1..].chars().all(|c| c.is_ascii_digit()))
            .map(|q| ConceptId::new(format!("wd:{q}")))
            .into_iter()
            .collect();
        things.extend(mentioned(k, text)?);
        for thing in things {
            if let Some(name) = k.entity_name(&thing, lang)? {
                cx.remember_entity(talos_core::Entity {
                    concept: thing.as_str().to_owned(),
                    name,
                    intent: "wikipedia.about".to_owned(),
                    property: None,
                });
            }
        }
        Ok(())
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
        let ids = people;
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
        // The one person answered, for «¿dónde nació?» after it.
        if let ([one], [name]) = (ids, people.as_slice()) {
            cx.remember_entity(talos_core::Entity {
                concept: one.as_str().to_owned(),
                name: name.clone(),
                intent: "entities.work".to_owned(),
                property: None,
            });
        }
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
        let has = |thing: &ConceptId| -> Result<bool, Error> {
            for property in wanted {
                if holds(k, thing, property)? {
                    return Ok(true);
                }
            }
            Ok(false)
        };
        let found = candidates(k, subject, &has)?;
        if !same_fact(k, &found, wanted)?
            && let Some(ask) = which_one(cx, k, lang, "subject", &found, offer.property.as_ref())?
        {
            return Ok(ask);
        }
        for (_, thing) in &found {
            for property in wanted {
                if let Some(result) = fact_reply(cx, k, lang, thing, property)? {
                    return Ok(result);
                }
            }
        }
        // Held, with what was asked, but nothing to answer from it (an age
        // past [`OLDEST`]): unknown, with no other name offered.
        if let Some((_, thing)) = found.first() {
            let name = k.entity_name(thing, lang)?.unwrap_or_else(|| subject.to_owned());
            return Ok(SkillResult::Unable(Message::new("unknown_fact").var("subject", name)));
        }
        // Held without what was asked («la densidad del catalán»): no typo,
        // so no other name offered.
        if readings(subject).iter().any(|r| k.entities_named(r).is_ok_and(|f| !f.is_empty())) {
            cx.report("subject", Value::Text(subject.to_owned()));
            return Ok(SkillResult::Unable(Message::new("unknown_fact").var("subject", subject.to_owned())));
        }
        suggest(cx, k, lang, subject, "subject", "unknown_fact", offer, has)
    }

    /// Whether a thing has a property, as an object or as a value.
    fn holds(k: &Knowledge, thing: &ConceptId, property: &Property) -> Result<bool, Error> {
        let literal = |predicate: &str| -> Result<bool, Error> {
            Ok(!k.entity_literals(thing, predicate)?.is_empty())
        };
        Ok(match property.shape {
            Shape::Items => !k.entity_objects(thing, property.predicate)?.is_empty(),
            Shape::Age => literal("born_on")? || literal("published")?,
            Shape::Density => literal("population")? && literal("area")?,
            _ => literal(property.predicate)?,
        })
    }

    /// The thing a "which one?" answer chose: the concept the option
    /// carried as its value ("wd:Q44210"), as the last answer's thing is
    /// kept. Not a name anyone types.
    pub(super) fn chosen(text: &str, intent: &str) -> Option<talos_core::Entity> {
        let (scheme, rest) = text.split_once(':')?;
        let id = !scheme.is_empty()
            && scheme.chars().all(|c| c.is_ascii_lowercase())
            && !rest.is_empty()
            && rest.chars().all(|c| c.is_ascii_alphanumeric());
        id.then(|| talos_core::Entity {
            concept: text.to_owned(),
            name: text.to_owned(),
            intent: intent.to_owned(),
            property: None,
        })
    }

    /// The things a typed name names that have what was asked, with their
    /// popularity ranks, most popular first: from the first reading of the
    /// name ([`readings`]) that names any.
    fn candidates(
        k: &Knowledge,
        typed: &str,
        has: &impl Fn(&ConceptId) -> Result<bool, Error>,
    ) -> Result<Vec<(i64, ConceptId)>, Error> {
        for reading in readings(typed) {
            let mut out = Vec::new();
            for (rank, thing) in k.entities_named_ranked(&reading)? {
                if has(&thing)? {
                    out.push((rank, thing));
                }
            }
            if !out.is_empty() {
                return Ok(out);
            }
        }
        Ok(Vec::new())
    }

    /// One link of a chain: the words that lead to the inner subject (and
    /// follow it), and the predicates followed, each step trying its
    /// options in order (a place's country, else a person's nationality).
    struct Link {
        lead: &'static str,
        tail: &'static str,
        steps: &'static [&'static [&'static str]],
    }

    const fn link(lead: &'static str, tail: &'static str, steps: &'static [&'static [&'static str]]) -> Link {
        Link { lead, tail, steps }
    }

    const BORN_COUNTRY: &[&[&str]] = &[&["born_in"], &["country"]];

    /// The links a subject may describe, in the match form, the longest
    /// lead first; a lead ending in «de » also reads «del ».
    const LINKS: &[Link] = &[
        link("pais donde nacio ", "", BORN_COUNTRY),
        link("pais de nacimiento de ", "", BORN_COUNTRY),
        link("pais natal de ", "", BORN_COUNTRY),
        link("country where ", " was born", BORN_COUNTRY),
        link("country of birth of ", "", BORN_COUNTRY),
        link("lugar de nacimiento de ", "", &[&["born_in"]]),
        link("ciudad de nacimiento de ", "", &[&["born_in"]]),
        link("ciudad natal de ", "", &[&["born_in"]]),
        link("pueblo natal de ", "", &[&["born_in"]]),
        link("lugar donde nacio ", "", &[&["born_in"]]),
        link("ciudad donde nacio ", "", &[&["born_in"]]),
        link("birthplace of ", "", &[&["born_in"]]),
        link("place of birth of ", "", &[&["born_in"]]),
        link("hometown of ", "", &[&["born_in"]]),
        link("place where ", " was born", &[&["born_in"]]),
        link("city where ", " was born", &[&["born_in"]]),
        link("lugar donde murio ", "", &[&["died_in"]]),
        link("ciudad donde murio ", "", &[&["died_in"]]),
        link("place where ", " died", &[&["died_in"]]),
        link("city where ", " died", &[&["died_in"]]),
        link("capital de ", "", &[&["capital"]]),
        link("capital of ", "", &[&["capital"]]),
        link("pais de ", "", &[&["country", "nationality"]]),
        link("country of ", "", &[&["country", "nationality"]]),
        link("continente de ", "", &[&["continent"]]),
        link("continent of ", "", &[&["continent"]]),
        link("director de ", "", &[&["directed_by"]]),
        link("directora de ", "", &[&["directed_by"]]),
        link("director of ", "", &[&["directed_by"]]),
        link("autor de ", "", &[&["written_by"]]),
        link("autora de ", "", &[&["written_by"]]),
        link("escritor de ", "", &[&["written_by"]]),
        link("escritora de ", "", &[&["written_by"]]),
        link("author of ", "", &[&["written_by"]]),
        link("writer of ", "", &[&["written_by"]]),
        link("moneda de ", "", &[&["currency"]]),
        link("currency of ", "", &[&["currency"]]),
        link("idioma oficial de ", "", &[&["official_language"]]),
        link("lengua oficial de ", "", &[&["official_language"]]),
        link("idioma de ", "", &[&["official_language"]]),
        link("lengua de ", "", &[&["official_language"]]),
        link("official language of ", "", &[&["official_language"]]),
        link("language of ", "", &[&["official_language"]]),
    ];

    impl Link {
        /// The inner subject, when `text` (the match form, without a
        /// leading article) is this link.
        fn inner<'t>(&self, text: &'t str) -> Option<&'t str> {
            let rest = text.strip_prefix(self.lead).or_else(|| {
                let stem = self.lead.strip_suffix("de ")?;
                text.strip_prefix(stem)?.strip_prefix("del ")
            })?;
            let inner = rest.strip_suffix(self.tail)?.trim();
            (!inner.is_empty()).then_some(inner)
        }
    }

    /// A chain followed: the thing reached, each step (the predicate, from
    /// what, to what), and the step that could not be followed, if any.
    struct Chain {
        thing: ConceptId,
        steps: Vec<(&'static str, ConceptId, ConceptId)>,
        missing: Option<ConceptId>,
    }

    /// How many links a chain may have besides the name inside them.
    const LINKED: usize = 2;

    /// The chain a subject describes, if it is one: the most popular
    /// thing of the inner name that has what the link reads (or an inner
    /// chain, within [`LINKED`]), then the first value of each step.
    fn resolve(k: &Knowledge, text: &str, links: usize) -> Result<Option<Chain>, Error> {
        if links == 0 {
            return Ok(None);
        }
        let keyed = talos_core::knowledge::key(text);
        let bare = ["el ", "la ", "los ", "las ", "the "]
            .iter()
            .find_map(|a| keyed.strip_prefix(a))
            .unwrap_or(&keyed);
        for link in LINKS {
            let Some(inner) = link.inner(bare) else {
                continue;
            };
            let first = link.steps[0];
            let has = |t: &ConceptId| -> Result<bool, Error> {
                for p in first {
                    if !k.entity_objects(t, p)?.is_empty() {
                        return Ok(true);
                    }
                }
                Ok(false)
            };
            let mut chain = match candidates(k, inner, &has)?.into_iter().next() {
                Some((_, thing)) => Chain { thing, steps: Vec::new(), missing: None },
                None => match resolve(k, inner, links - 1)? {
                    Some(chain) if chain.missing.is_none() => chain,
                    Some(chain) => return Ok(Some(chain)),
                    None => continue,
                },
            };
            for options in link.steps {
                let from = chain.thing.clone();
                let mut next = None;
                for p in *options {
                    if let Some(to) = k.entity_objects(&from, p)?.into_iter().find(|t| *t != from) {
                        next = Some((*p, to));
                        break;
                    }
                }
                let Some((p, to)) = next else {
                    chain.missing = Some(from);
                    return Ok(Some(chain));
                };
                chain.steps.push((p, from, to.clone()));
                chain.thing = to;
            }
            return Ok(Some(chain));
        }
        Ok(None)
    }

    /// A kind of thing a list or a superlative reads (docs/spec/entities.md,
    /// lists and superlatives), told by the facts a thing has.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub(super) enum Kind {
        Country,
        River,
        Island,
        City,
        Division,
    }

    /// A figure a superlative ranks by.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub(super) enum Figure {
        Population,
        Area,
        Length,
    }

    impl Figure {
        pub(super) fn parse(text: &str) -> Option<Self> {
            match text {
                "population" => Some(Self::Population),
                "area" => Some(Self::Area),
                "length" => Some(Self::Length),
                _ => None,
            }
        }

        fn predicate(self) -> &'static str {
            match self {
                Self::Population => "population",
                Self::Area => "area",
                Self::Length => "length",
            }
        }

        fn shape(self) -> Shape {
            match self {
                Self::Population => Shape::Count,
                Self::Area => Shape::Area,
                Self::Length => Shape::Length,
            }
        }

        /// The figure «el más grande» of a kind means: area for a country
        /// or an island, population for a city, length for a river.
        pub(super) fn size_of(kind: Kind) -> Option<Self> {
            match kind {
                Kind::Country | Kind::Island => Some(Self::Area),
                Kind::City => Some(Self::Population),
                Kind::River => Some(Self::Length),
                Kind::Division => None,
            }
        }

        /// Whether things of a kind are ranked by this figure, this way: not
        /// the least populous city (hamlets of one), nor a country by length.
        pub(super) fn ranks(self, kind: Kind, least: bool) -> bool {
            match (kind, self) {
                (Kind::Country | Kind::Island, Self::Population | Self::Area) | (Kind::River, Self::Length) => true,
                (Kind::City, Self::Population) => !least,
                _ => false,
            }
        }
    }

    /// How far down a ranking a follow-up may step («¿y el décimo?»).
    pub(super) const DEEPEST: usize = 10;

    /// The place in a ranking an ordinal says: «segunda», "third".
    pub(super) fn ordinal(word: &str) -> Option<usize> {
        let key = talos_core::knowledge::key(word);
        let stems: [(&str, usize); 18] = [
            ("segund", 2), ("tercer", 3), ("cuart", 4), ("quint", 5), ("sext", 6),
            ("septim", 7), ("octav", 8), ("noven", 9), ("decim", 10),
            ("second", 2), ("third", 3), ("fourth", 4), ("fifth", 5), ("sixth", 6),
            ("seventh", 7), ("eighth", 8), ("ninth", 9), ("tenth", 10),
        ];
        stems.iter().find(|(stem, _)| key.starts_with(stem)).map(|(_, n)| *n)
    }

    /// «el siguiente», "the next one": one further down.
    pub(super) fn is_next(word: &str) -> bool {
        matches!(talos_core::knowledge::key(word).as_str(), "siguiente" | "next")
    }

    /// A ranking asked: kept, for follow-ups, in the remembered winner's
    /// `property` («¿y el segundo?», «¿y en Asia?»).
    #[derive(Debug, Clone)]
    pub(super) struct Ranking {
        pub(super) kind: Kind,
        pub(super) figure: Figure,
        pub(super) least: bool,
        /// 1 for the first.
        pub(super) nth: usize,
        /// `None` for the world.
        pub(super) place: Option<String>,
    }

    impl Ranking {
        fn key(&self) -> String {
            let order = if self.least { "least" } else { "most" };
            let place = self.place.as_deref().unwrap_or_default();
            format!("rank:{}:{}:{order}:{}:{place}", self.kind.id(), self.figure.predicate(), self.nth)
        }

        fn parse(key: &str) -> Option<Self> {
            let mut parts = key.splitn(6, ':');
            if parts.next()? != "rank" {
                return None;
            }
            let kind = Kind::parse(parts.next()?)?;
            let figure = Figure::parse(parts.next()?)?;
            let least = parts.next()? == "least";
            let nth = parts.next()?.parse().ok()?;
            let place = Some(parts.next()?.to_owned()).filter(|p| !p.is_empty());
            Some(Self { kind, figure, least, nth, place })
        }
    }

    /// A list asked, kept as a [`Ranking`] is.
    pub(super) struct Listing {
        pub(super) kind: Kind,
        pub(super) count: bool,
    }

    impl Listing {
        fn key(kind: Kind, count: bool, place: &str) -> String {
            format!("list:{}:{}:{place}", kind.id(), u8::from(count))
        }

        fn parse(key: &str) -> Option<Self> {
            let mut parts = key.splitn(4, ':');
            if parts.next()? != "list" {
                return None;
            }
            let kind = Kind::parse(parts.next()?)?;
            let count = parts.next()? == "1";
            Some(Self { kind, count })
        }
    }

    /// The question of the last turn, when it was a list, a ranking or a
    /// follow-up of one, and its answer named a thing.
    fn last_question(cx: &Context<'_>) -> Option<String> {
        let previous = cx.conversation().last_intent()?.as_str();
        if !matches!(previous, "entities.list" | "entities.rank" | "entities.place") {
            return None;
        }
        cx.conversation().last_entity()?.property.clone()
    }

    /// The last ranking, if the last turn answered one.
    pub(super) fn last_ranking(cx: &Context<'_>) -> Option<Ranking> {
        Ranking::parse(&last_question(cx)?)
    }

    /// The last list, if the last turn answered one.
    pub(super) fn last_listing(cx: &Context<'_>) -> Option<Listing> {
        Listing::parse(&last_question(cx)?)
    }

    /// Where a list or a superlative looks.
    enum Scope {
        World,
        Continent(ConceptId),
        Country(ConceptId),
        Division(ConceptId),
    }

    impl Kind {
        pub(super) fn parse(text: &str) -> Option<Self> {
            match text {
                "country" => Some(Self::Country),
                "river" => Some(Self::River),
                "island" => Some(Self::Island),
                "city" => Some(Self::City),
                "division" => Some(Self::Division),
                _ => None,
            }
        }

        fn id(self) -> &'static str {
            match self {
                Self::Country => "country",
                Self::River => "river",
                Self::Island => "island",
                Self::City => "city",
                Self::Division => "division",
            }
        }

        /// The predicates a thing of this kind has and has not.
        fn reading(self) -> (&'static [&'static str], &'static [&'static str]) {
            match self {
                Self::Country => (&["continent", "currency"], &[]),
                Self::River => (&["length", "mouth"], &[]),
                Self::Island => (&["body_of_water", "area"], &["length", "mouth"]),
                Self::City => (
                    &["population", "area", "elevation", "located_in"],
                    &["capital", "continent", "length", "body_of_water", "currency"],
                ),
                Self::Division => (&[], &[]),
            }
        }

        /// The things of this kind in some containers: countries, a
        /// continent for countries, a place for divisions; or the world's
        /// with none (not for a city, whose reading needs its countries).
        fn members(self, k: &Knowledge, containers: &[ConceptId], figure: Option<Figure>) -> Result<Vec<talos_core::knowledge::Member>, Error> {
            let (need, lack) = self.reading();
            let world = containers.is_empty();
            let (link, need) = match self {
                Self::Division => ("located_in", need),
                Self::Country if !world => ("continent", &need[1..]),
                _ if !world => ("country", need),
                _ => (need[0], &need[1..]),
            };
            k.entities_within(&talos_core::knowledge::Within {
                containers,
                link,
                need,
                lack,
                figure: figure.map(Figure::predicate),
                popular: true,
            })
        }
    }

    /// The fewest people per km² a city has (a region, an island or a
    /// metropolitan area has fewer); a place with no area is no city (most
    /// metropolitan areas have none).
    const CITY_DENSITY: f64 = 300.0;

    /// Words in the name of a metropolitan area, which the pack holds with
    /// the facts of a city (as it does a district or a region, told by
    /// the words in [`dense`]).
    const METRO: &[&str] = &["metropolitan area", "metroplex", "area metropolitana", "zona metropolitana", "region metropolitana"];

    /// Whether a member read as a city is one: dense enough, and not named
    /// as a metropolitan area.
    fn dense(k: &Knowledge, member: &talos_core::knowledge::Member) -> Result<bool, Error> {
        for lang in [Lang::En, Lang::Es] {
            let name = talos_core::knowledge::key(&k.entity_name(&member.concept, lang)?.unwrap_or_default());
            let division = name.split(' ').any(|w| matches!(w, "region" | "district" | "distrito" | "county" | "condado" | "comarca"));
            if division || name.starts_with("greater ") || METRO.iter().any(|m| name.contains(m)) {
                return Ok(false);
            }
        }
        let number = |raw: Option<String>| raw.and_then(|r| r.parse::<f64>().ok());
        let people = match number(member.figure.clone()) {
            Some(n) => Some(n),
            None => number(k.entity_literals(&member.concept, "population")?.into_iter().next()),
        };
        let area = number(k.entity_literals(&member.concept, "area")?.into_iter().next());
        Ok(match (people, area) {
            (Some(people), Some(m2)) if m2 > 0.0 => people / (m2 / 1e6) >= CITY_DENSITY,
            _ => false,
        })
    }

    /// «el mundo», "the world": no container.
    pub(super) fn is_world(place: &str) -> bool {
        let keyed = talos_core::knowledge::key(place);
        let bare = keyed.strip_prefix("el ").or_else(|| keyed.strip_prefix("the ")).unwrap_or(&keyed);
        matches!(bare, "mundo" | "planeta" | "tierra" | "world" | "planet" | "earth" | "globe")
    }

    /// Where a typed place leads: the most popular thing it names that is
    /// a continent, a country or a place with divisions.
    fn scope(k: &Knowledge, place: &str) -> Result<Option<Scope>, Error> {
        let continent = |t: &ConceptId| -> Result<bool, Error> { Ok(!k.entity_subjects(t, "continent")?.is_empty()) };
        let country = |t: &ConceptId| -> Result<bool, Error> {
            Ok(!k.entity_objects(t, "continent")?.is_empty() && !k.entity_objects(t, "currency")?.is_empty())
        };
        let divided = |t: &ConceptId| -> Result<bool, Error> { Ok(!k.entity_subjects(t, "located_in")?.is_empty()) };
        let any = |t: &ConceptId| -> Result<bool, Error> { Ok(continent(t)? || country(t)? || divided(t)?) };
        let keyed = talos_core::knowledge::key(place);
        // Common names the pack does not hold for its continents.
        let place = match keyed.as_str() {
            "sudamerica" | "suramerica" | "sur de america" => "América del Sur",
            "norteamerica" | "norte de america" => "América del Norte",
            _ => place,
        };
        let Some((_, thing)) = candidates(k, place, &any)?.into_iter().next() else {
            return Ok(None);
        };
        Ok(Some(if continent(&thing)? {
            Scope::Continent(thing)
        } else if country(&thing)? {
            Scope::Country(thing)
        } else {
            Scope::Division(thing)
        }))
    }

    /// The things of a kind within a scope, each once, most popular first.
    fn gather(k: &Knowledge, kind: Kind, scope: &Scope, figure: Option<Figure>) -> Result<Vec<talos_core::knowledge::Member>, Error> {
        let countries = |continent: Option<&ConceptId>| -> Result<Vec<ConceptId>, Error> {
            let on: Vec<ConceptId> = continent.into_iter().cloned().collect();
            Ok(Kind::Country.members(k, &on, None)?.into_iter().map(|m| m.concept).collect())
        };
        let one = |c: &ConceptId| vec![c.clone()];
        Ok(match (kind, scope) {
            (Kind::Division, Scope::World) | (Kind::Country, Scope::Country(_) | Scope::Division(_)) => Vec::new(),
            (Kind::Division | Kind::Country, Scope::Continent(c) | Scope::Country(c) | Scope::Division(c)) => {
                kind.members(k, &one(c), figure)?
            }
            (Kind::City, Scope::World) => kind.members(k, &countries(None)?, figure)?,
            (_, Scope::World) => kind.members(k, &[], figure)?,
            (_, Scope::Continent(c)) => kind.members(k, &countries(Some(c))?, figure)?,
            (_, Scope::Country(c)) => kind.members(k, &one(c), figure)?,
            (_, Scope::Division(c)) => {
                // A division holds its places directly («provincia de
                // Granada»): its own things of the kind, if any.
                let (need, lack) = kind.reading();
                let need: Vec<&str> = need.iter().copied().filter(|p| *p != "located_in").collect();
                k.entities_within(&talos_core::knowledge::Within {
                    containers: &one(c),
                    link: "located_in",
                    need: &need,
                    lack,
                    figure: figure.map(Figure::predicate),
                    popular: true,
                })?
            }
        })
    }

    /// Whether a thing is inside a scope and of a kind, checked from the
    /// thing (for superlatives): the scope's countries are read once.
    struct Inside {
        world: bool,
        continent: Option<ConceptId>,
        countries: std::collections::HashSet<String>,
        division: Option<ConceptId>,
    }

    impl Inside {
        fn new(k: &Knowledge, scope: &Scope) -> Result<Self, Error> {
            let mut inside = Self { world: false, continent: None, countries: std::collections::HashSet::new(), division: None };
            match scope {
                Scope::World => inside.world = true,
                Scope::Continent(c) => {
                    inside.continent = Some(c.clone());
                    let on = [c.clone()];
                    inside.countries = Kind::Country.members(k, &on, None)?.into_iter().map(|m| m.concept.as_str().to_owned()).collect();
                }
                Scope::Country(c) => {
                    inside.countries.insert(c.as_str().to_owned());
                }
                Scope::Division(c) => inside.division = Some(c.clone()),
            }
            Ok(inside)
        }

        fn has(k: &Knowledge, thing: &ConceptId, predicate: &str) -> Result<bool, Error> {
            const LITERALS: &[&str] = &["population", "area", "elevation", "length"];
            Ok(if LITERALS.contains(&predicate) {
                !k.entity_literals(thing, predicate)?.is_empty()
            } else {
                !k.entity_objects(thing, predicate)?.is_empty()
            })
        }

        fn holds(&self, k: &Knowledge, kind: Kind, thing: &ConceptId) -> Result<bool, Error> {
            // The scope first: one read rules out most of the world.
            let countries = k.entity_objects(thing, "country")?;
            let inside = if self.world {
                kind != Kind::City || !countries.is_empty()
            } else if let Some(division) = &self.division {
                k.entity_objects(thing, "located_in")?.contains(division)
            } else if kind == Kind::Country {
                self.continent.as_ref().is_some_and(|c| k.entity_objects(thing, "continent").is_ok_and(|on| on.contains(c)))
            } else {
                countries.iter().any(|c| self.countries.contains(c.as_str()))
            };
            if !inside {
                return Ok(false);
            }
            let (need, lack) = kind.reading();
            // Then what rules most things out: a fact a country or a region
            // has, then the rarest fact of the kind.
            for p in lack {
                if Self::has(k, thing, p)? {
                    return Ok(false);
                }
            }
            for p in need.iter().rev() {
                if !Self::has(k, thing, p)? {
                    return Ok(false);
                }
            }
            Ok(true)
        }
    }

/// The `nth` thing of a kind in a scope by a figure, most (or least)
    /// first. Countries are few, and a country or a division holds its
    /// places in the reverse index: those are read whole and sorted. A
    /// continent or the world is walked from the top of the figure down,
    /// a few hundred at a time, checking each thing's kind and place: the
    /// packs hold no index by predicate, and reading every place of a
    /// continent costs more than a few checks.
    fn ranked_nth(
        k: &Knowledge,
        kind: Kind,
        scope: &Scope,
        figure: Figure,
        least: bool,
        nth: usize,
    ) -> Result<Option<talos_core::knowledge::Member>, Error> {
        let order = |(a, va): &(ConceptId, f64), (b, vb): &(ConceptId, f64)| {
            let by = if least { va.total_cmp(vb) } else { vb.total_cmp(va) };
            by.then_with(|| a.as_str().cmp(b.as_str()))
        };
        let inside = Inside::new(k, scope)?;
        let mut seen = 0;
        let mut check = |thing: ConceptId, value: f64| -> Result<Option<talos_core::knowledge::Member>, Error> {
            if !inside.holds(k, kind, &thing)? {
                return Ok(None);
            }
            let member = talos_core::knowledge::Member { concept: thing, rank: 0, figure: Some(value.to_string()) };
            if kind != Kind::City || dense(k, &member)? {
                seen += 1;
                if seen == nth {
                    return Ok(Some(member));
                }
            }
            Ok(None)
        };
        // Countries are few: read them all, sort, check from the top.
        if kind == Kind::Country {
            let mut ranked: Vec<(ConceptId, f64)> = gather(k, kind, scope, Some(figure))?
                .into_iter()
                .filter_map(|m| Some((m.concept, m.figure?.parse::<f64>().ok()?)))
                .filter(|(_, v)| *v > 0.0)
                .collect();
            ranked.sort_by(order);
            for (thing, value) in ranked {
                if let Some(best) = check(thing, value)? {
                    return Ok(Some(best));
                }
            }
            return Ok(None);
        }
        // A country or a division holds its places in the reverse index:
        // one read gives them all, to pass over everything else unchecked.
        let held: Option<std::collections::HashSet<String>> = match scope {
            Scope::Country(c) | Scope::Division(c) => Some(
                k.entities_within(&talos_core::knowledge::Within {
                    containers: std::slice::from_ref(c),
                    link: if matches!(scope, Scope::Division(_)) { "located_in" } else { "country" },
                    need: &[],
                    lack: &[],
                    figure: None,
                    popular: false,
                })?
                .into_iter()
                .map(|m| m.concept.as_str().to_owned())
                .collect(),
            ),
            _ => None,
        };
        // From the top of the figure down, a few hundred at a time.
        let mut done = 0;
        let mut limit = RANK_BATCH;
        let mut checked = std::collections::HashSet::new();
        loop {
            let ranked = k.entities_by_figure(figure.predicate(), least, limit)?;
            let whole = ranked.len() < limit;
            for (thing, value) in ranked.into_iter().skip(done) {
                done += 1;
                if held.as_ref().is_some_and(|h| !h.contains(thing.as_str())) {
                    continue;
                }
                // A thing with two values: only its first in this order.
                if !checked.insert(thing.as_str().to_owned()) {
                    continue;
                }
                if let Some(best) = check(thing, value)? {
                    return Ok(Some(best));
                }
            }
            if whole {
                return Ok(None);
            }
            limit = limit.saturating_mul(8);
        }
    }

    /// How many things a ranking reads at a time, from the top of its figure (eight times as many each time
    /// after).
    const RANK_BATCH: usize = 400;

    /// How many a list names before «y N más».
    const LISTED_PLACES: usize = 10;

    /// The things of a kind in a place, or how many; the place resolved is
    /// reported in `slot`, as [`answer_rank`] does.
    pub(super) fn answer_list(cx: &mut Context<'_>, lang: Lang, kind: Kind, place: &str, count: bool, slot: &str) -> Result<SkillResult, Error> {
        let Some(k) = store(cx) else {
            return Ok(SkillResult::Unable(Message::new("no_pack")));
        };
        let Some(scope) = scope(k, place)? else {
            cx.report(slot, Value::Text(place.to_owned()));
            return Ok(SkillResult::Unable(Message::new("unknown_fact").var("subject", place.to_owned())));
        };
        let container = match &scope {
            Scope::Continent(c) | Scope::Country(c) | Scope::Division(c) => c.clone(),
            Scope::World => unreachable!("a list always has a place"),
        };
        let where_ = k.entity_name(&container, lang)?.unwrap_or_else(|| place.to_owned());
        cx.report(slot, Value::Text(where_.clone()));
        let kinds = piece(cx, SKILL, lang, &format!("k_{}", kind.id()), &[]);
        // Cities by population: a town's popularity in the pack says little
        // about its size.
        let figure = (kind == Kind::City).then_some(Figure::Population);
        let mut members = gather(k, kind, &scope, figure)?;
        if figure.is_some() {
            let size = |m: &talos_core::knowledge::Member| m.figure.as_deref().and_then(|f| f.parse::<f64>().ok()).unwrap_or(0.0);
            members.sort_by(|a, b| size(b).total_cmp(&size(a)).then_with(|| a.rank.cmp(&b.rank)));
        }
        if members.is_empty() {
            return Ok(SkillResult::Unable(Message::new("list_none").var("kinds", kinds).var("place", where_)));
        }
        let full = kind == Kind::Country && matches!(scope, Scope::Continent(_));
        let total = members.len().to_string();
        // «Oceanía tiene 1 país»: only countries are counted.
        let counted = if members.len() == 1 { piece(cx, SKILL, lang, "k_country_one", &[]) } else { kinds.clone() };
        if count {
            if !full {
                return Ok(SkillResult::Unable(Message::new("list_uncounted").var("kinds", kinds).var("place", where_)));
            }
            // «¿y en Asia?» after a count: the place, with the question.
            cx.remember_entity(talos_core::Entity {
                concept: container.as_str().to_owned(),
                name: where_.clone(),
                intent: "entities.list".to_owned(),
                property: Some(Listing::key(kind, count, &where_)),
            });
            return Ok(SkillResult::Answer(Message::new("list_count").var("place", where_).var("n", total).var("kinds", counted)));
        }
        let mut shown: Vec<ConceptId> = Vec::new();
        for m in &members {
            if shown.len() == LISTED_PLACES {
                break;
            }
            if kind != Kind::City || dense(k, m)? {
                shown.push(m.concept.clone());
            }
        }
        let items = join(&names(k, &shown, lang)?, &piece(cx, SKILL, lang, "word_and", &[]));
        if let Some(first) = shown.first() {
            cx.remember_entity(talos_core::Entity {
                concept: first.as_str().to_owned(),
                name: k.entity_name(first, lang)?.unwrap_or_default(),
                intent: "entities.list".to_owned(),
                property: Some(Listing::key(kind, count, &where_)),
            });
        }
        let message = if !full {
            let id = if matches!(kind, Kind::Country | Kind::River) { "list_some_m" } else { "list_some_f" };
            Message::new(id).var("kinds", kinds).var("place", where_).var("items", items)
        } else if members.len() > LISTED_PLACES {
            let names: Vec<String> = names(k, &shown, lang)?;
            let rest = (members.len() - LISTED_PLACES).to_string();
            Message::new("list_more").var("place", where_).var("n", total).var("kinds", kinds).var("items", names.join(", ")).var("rest", rest)
        } else {
            Message::new("list_full").var("place", where_).var("n", total).var("kinds", counted).var("items", items)
        };
        Ok(SkillResult::Answer(message))
    }

    /// The thing at a ranking's place; the place resolved is reported in
    /// `slot` (`place`, or a swap's `subject`).
    pub(super) fn answer_rank(cx: &mut Context<'_>, lang: Lang, ranking: &Ranking, slot: &str) -> Result<SkillResult, Error> {
        let Ranking { kind, figure, least, nth, .. } = *ranking;
        let place = ranking.place.as_deref();
        let Some(k) = store(cx) else {
            return Ok(SkillResult::Unable(Message::new("no_pack")));
        };
        let (scope, where_) = match place {
            None => (Scope::World, None),
            Some(place) => {
                let Some(scope) = scope(k, place)? else {
                    cx.report(slot, Value::Text(place.to_owned()));
                    return Ok(SkillResult::Unable(Message::new("unknown_fact").var("subject", place.to_owned())));
                };
                let container = match &scope {
                    Scope::Continent(c) | Scope::Country(c) | Scope::Division(c) => c.clone(),
                    Scope::World => unreachable!("a place is no world"),
                };
                let name = k.entity_name(&container, lang)?.unwrap_or_else(|| place.to_owned());
                cx.report(slot, Value::Text(name.clone()));
                (scope, Some(name))
            }
        };
        // «el segundo país…», «la tercera ciudad…».
        let ordinal = if nth > 1 {
            let gender = if matches!(kind, Kind::Island | Kind::City) { "f" } else { "m" };
            format!("{} ", piece(cx, SKILL, lang, &format!("nth_{gender}_{nth}"), &[]))
        } else {
            String::new()
        };
        let what = piece(
            cx,
            SKILL,
            lang,
            &format!("r_{}_{}_{}", kind.id(), figure.predicate(), if least { "least" } else { "most" }),
            &[("nth", &ordinal)],
        );
        let scoped = match &where_ {
            None => piece(cx, SKILL, lang, "r_world", &[]),
            Some(name) => piece(cx, SKILL, lang, "r_in", &[("place", name)]),
        };
        let best = ranked_nth(k, kind, &scope, figure, least, nth)?;
        let Some(best) = best else {
            return Ok(SkillResult::Unable(Message::new("rank_none").var("what", what).var("scope", scoped)));
        };
        let name = k.entity_name(&best.concept, lang)?.unwrap_or_default();
        let raw = best.figure.unwrap_or_default();
        let value = written(cx, &raw, figure.shape(), lang).unwrap_or(raw);
        let year: String = k.entities_version().map_or_default(|v| v.chars().take(4).collect());
        let figure_text = piece(cx, SKILL, lang, &format!("rf_{}", figure.predicate()), &[("n", &value), ("year", &year)]);
        cx.remember_entity(talos_core::Entity {
            concept: best.concept.as_str().to_owned(),
            name: name.clone(),
            intent: "entities.rank".to_owned(),
            property: Some(Ranking { place: where_.clone(), ..ranking.clone() }.key()),
        });
        Ok(SkillResult::Answer(
            Message::new("rank").var("what", capitalise(&what)).var("scope", scoped).var("name", name).var("figure", figure_text),
        ))
    }

    /// What a chained subject is asked: a fact, or a person's works.
    #[derive(Clone, Copy)]
    pub(super) enum Asked<'a> {
        Fact(&'a [&'a Property]),
        Works(&'a [bool]),
    }

    /// The answer about the thing a chain reaches, after a sentence per
    /// link («La capital de Francia es París.»); a link that cannot be
    /// followed is said after the ones that could. `None` when the subject
    /// is no chain, or there is no pack.
    pub(super) fn answer_chain(
        cx: &mut Context<'_>,
        lang: Lang,
        subject: &str,
        asked: Asked<'_>,
    ) -> Result<Option<SkillResult>, Error> {
        let Some(k) = store(cx) else {
            return Ok(None);
        };
        let Some(chain) = resolve(k, subject, LINKED)? else {
            return Ok(None);
        };
        let name = |c: &ConceptId| -> Result<String, Error> { Ok(k.entity_name(c, lang)?.unwrap_or_default()) };
        let mut lead: Vec<String> = Vec::new();
        for (predicate, from, to) in &chain.steps {
            let from = name(from)?;
            let mut to = name(to)?;
            if lang == Lang::Es && matches!(*predicate, "currency" | "official_language") {
                to = lowercase_first(&to);
            }
            let id = format!("c_{predicate}");
            lead.push(capitalise(&piece(cx, SKILL, lang, &id, &[("from", &from), ("to", &to)])));
        }
        let lead = lead.join(" ");
        let wrap = |cx: &Context<'_>, m: Message| -> Message {
            let vars: Vec<(&str, &str)> = m.vars.iter().map(|(k, v)| (k.as_str(), v.as_str())).collect();
            let text = piece(cx, SKILL, lang, m.id, &vars);
            Message::new("chained").var("lead", lead.clone()).var("text", text)
        };
        if let Some(stuck) = &chain.missing {
            let stuck = name(stuck)?;
            cx.report("subject", Value::Text(stuck.clone()));
            let m = Message::new("unknown_fact").var("subject", stuck);
            return Ok(Some(SkillResult::Unable(if lead.is_empty() { m } else { wrap(cx, m) })));
        }
        let reached = talos_core::Entity {
            concept: chain.thing.as_str().to_owned(),
            name: name(&chain.thing)?,
            intent: String::new(),
            property: None,
        };
        let result = match asked {
            Asked::Fact(wanted) => answer_fact_of(cx, lang, &reached, wanted)?,
            Asked::Works(wanted) => answer_works_of(cx, lang, &reached, wanted)?,
        };
        Ok(Some(match result {
            SkillResult::Answer(m) => SkillResult::Answer(wrap(cx, m)),
            SkillResult::Unable(m) => SkillResult::Unable(wrap(cx, m)),
            other => other,
        }))
    }

    /// The things "which one?" would choose among: every one within
    /// [`SECOND`] of the most popular, in the order found.
    fn rivals(found: &[(i64, ConceptId)]) -> Vec<&ConceptId> {
        let Some((first, _)) = found.first() else {
            return Vec::new();
        };
        found
            .iter()
            .filter(|(rank, _)| *rank < (first + 1) * SECOND)
            .map(|(_, thing)| thing)
            .collect()
    }

    /// What a work answers to "who directed / wrote it?": whether by its
    /// author, and its people sorted by id, from the first of `wanted` it
    /// has.
    fn people_of(
        k: &Knowledge,
        thing: &ConceptId,
        wanted: &[bool],
    ) -> Result<Option<(bool, Vec<ConceptId>)>, Error> {
        for &author in wanted {
            let predicate = if author { "written_by" } else { "directed_by" };
            let mut people = k.entity_objects(thing, predicate)?;
            if !people.is_empty() {
                people.sort();
                return Ok(Some((author, people)));
            }
        }
        Ok(None)
    }

    /// One answer for all (v0.9): when every work "which one?" would
    /// choose among has the same people, the answer names the set («Las
    /// películas llamadas «X» de 2001, 2002 y 2003 son de Y»), with no
    /// question. `None` when there is one work, or the people differ.
    fn same_people(
        cx: &mut Context<'_>,
        k: &Knowledge,
        lang: Lang,
        title: &str,
        found: &[(i64, ConceptId)],
        wanted: &[bool],
    ) -> Result<Option<SkillResult>, Error> {
        let works = rivals(found);
        if works.len() < 2 {
            return Ok(None);
        }
        let mut answer: Option<(bool, Vec<ConceptId>)> = None;
        for work in &works {
            let Some(this) = people_of(k, work, wanted)? else {
                return Ok(None);
            };
            match &answer {
                Some(first) if *first != this => return Ok(None),
                Some(_) => {}
                None => answer = Some(this),
            }
        }
        let Some((author, ids)) = answer else {
            return Ok(None);
        };
        // The people in the order the most popular work gives them.
        let ordered = {
            let predicate = if author { "written_by" } else { "directed_by" };
            k.entity_objects(works[0], predicate)?
        };
        let people = names(k, &ordered, lang)?;
        if people.is_empty() {
            return Ok(None);
        }
        let mut years: Vec<i64> = Vec::new();
        for work in &works {
            if let Some(year) = k
                .entity_literals(work, "published")?
                .first()
                .and_then(|d| year_of(d))
                .and_then(|y| y.parse().ok())
            {
                years.push(year);
            }
        }
        years.sort_unstable();
        years.dedup();
        let and = piece(cx, SKILL, lang, "word_and", &[]);
        let years: Vec<String> = years.iter().map(ToString::to_string).collect();
        let years = if years.is_empty() {
            String::new()
        } else {
            piece(cx, SKILL, lang, "p_from_years", &[("years", &join(&years, &and))])
        };
        // The name as the pack writes it ("The Lord of the Rings"), else as
        // typed.
        let mut work = title.trim().to_owned();
        'readings: for reading in readings(title) {
            for (thing, name) in k.entities_written(&reading)? {
                if works.contains(&&thing) {
                    work = name;
                    break 'readings;
                }
            }
        }
        cx.report("work", Value::Text(work.clone()));
        if let ([one], [name]) = (ids.as_slice(), people.as_slice()) {
            cx.remember_entity(talos_core::Entity {
                concept: one.as_str().to_owned(),
                name: name.clone(),
                intent: "entities.work".to_owned(),
                property: None,
            });
        }
        Ok(Some(SkillResult::Answer(
            Message::new(if author { "author_same" } else { "director_same" })
                .var("work", work)
                .var("years", years)
                .var("people", join(&people, &and)),
        )))
    }

    /// Whether every thing "which one?" would choose among gives the same
    /// answer to the first of `wanted` it has (v0.9): then the most
    /// popular answers, with no question. Compared by the pack's ids and
    /// values, never by names.
    fn same_fact(k: &Knowledge, found: &[(i64, ConceptId)], wanted: &[&Property]) -> Result<bool, Error> {
        let things = rivals(found);
        if things.len() < 2 {
            return Ok(false);
        }
        let mut first: Option<(&str, Vec<String>)> = None;
        for thing in things {
            let mut key = None;
            for property in wanted {
                if holds(k, thing, property)? {
                    key = Some((property.name, fact_key(k, thing, property)?));
                    break;
                }
            }
            let Some(key) = key else {
                return Ok(false);
            };
            match &first {
                Some(f) if *f != key => return Ok(false),
                Some(_) => {}
                None => first = Some(key),
            }
        }
        Ok(true)
    }

    /// What a thing's answer to a property is made of: its objects' ids,
    /// or the values the answer reads (both dates for an age, population
    /// and area for a density), sorted.
    fn fact_key(k: &Knowledge, thing: &ConceptId, property: &Property) -> Result<Vec<String>, Error> {
        let predicates: &[&str] = match property.shape {
            Shape::Items => {
                let mut ids: Vec<String> = k
                    .entity_objects(thing, property.predicate)?
                    .into_iter()
                    .map(|c| c.as_str().to_owned())
                    .collect();
                ids.sort();
                return Ok(ids);
            }
            Shape::Age => &["born_on", "died_on", "published"],
            Shape::Density => &["population", "area"],
            Shape::Since => &["died_on"],
            _ => std::slice::from_ref(&property.predicate),
        };
        let mut values = Vec::new();
        for predicate in predicates {
            let mut these = k.entity_literals(thing, predicate)?;
            these.sort();
            values.push(format!("{predicate}={}", these.join("|")));
        }
        Ok(values)
    }

    /// What tells a thing from another of its name: a work's year, a
    /// place's country (or the place it is in), a person's year of birth.
    fn describe(k: &Knowledge, thing: &ConceptId, lang: Lang) -> Result<Option<String>, Error> {
        if let Some(year) = k
            .entity_literals(thing, "published")?
            .first()
            .and_then(|d| year_of(d))
        {
            return Ok(Some(year));
        }
        for predicate in ["country", "located_in"] {
            if let Some(place) = k
                .entity_objects(thing, predicate)?
                .into_iter()
                .find(|p| p != thing)
                && let Some(name) = k.entity_name(&place, lang)?
            {
                return Ok(Some(name));
            }
        }
        Ok(k.entity_literals(thing, "born_on")?
            .first()
            .and_then(|d| year_of(d)))
    }

    /// "Which one?" when the two most popular things of a name are close
    /// ([`SECOND`]) and can be told apart: two options, each by its name
    /// and what tells it apart, chosen by that, by its name, or by its
    /// place ("la primera"). `None` when one is the clear favourite, or
    /// the two cannot be told apart: the most popular answers, as before.
    fn which_one(
        cx: &mut Context<'_>,
        k: &Knowledge,
        lang: Lang,
        slot: &str,
        found: &[(i64, ConceptId)],
        property: Option<&Value>,
    ) -> Result<Option<SkillResult>, Error> {
        let [(first, a), (second, b), ..] = found else {
            return Ok(None);
        };
        if *second >= (first + 1) * SECOND {
            return Ok(None);
        }
        let (Some(name_a), Some(name_b)) = (k.entity_name(a, lang)?, k.entity_name(b, lang)?)
        else {
            return Ok(None);
        };
        let (Some(about_a), Some(about_b)) = (describe(k, a, lang)?, describe(k, b, lang)?) else {
            return Ok(None);
        };
        if talos_core::knowledge::key(&about_a) == talos_core::knowledge::key(&about_b) {
            return Ok(None);
        }
        let names = |name: &str, about: &str, other: &str| -> Vec<String> {
            let mut out = vec![format!("{name} {about}"), about.to_owned()];
            if talos_core::knowledge::key(name) != talos_core::knowledge::key(other) {
                out.extend(choice_names(name));
            }
            out
        };
        let option = |cx: &Context<'_>, name: &str, about: &str| {
            piece(cx, SKILL, lang, "p_option", &[("name", name), ("about", about)])
        };
        let text_a = option(cx, &name_a, &about_a);
        let text_b = option(cx, &name_b, &about_b);
        let mut expectation = Expectation::choice(
            slot,
            vec![
                Choice::new(a.as_str(), names(&name_a, &about_a, &name_b)),
                Choice::new(b.as_str(), names(&name_b, &about_b, &name_a)),
                Choice::new(NEITHER, NEITHER_NAMES),
            ],
        );
        if let Some(p) = property {
            expectation = expectation.keeping("property", p.clone());
        }
        Ok(Some(SkillResult::Ask(
            expectation,
            Message::new("which_one").var("a", text_a).var("b", text_b),
        )))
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
        let mut answered: Option<(ConceptId, String)> = None;
        let mut computed: Option<(&'static str, Vec<(&'static str, String)>)> = None;
        let (value, many) = if matches!(property.shape, Shape::Age | Shape::Density | Shape::Since) {
            let Some((id, value, vars)) = derived(cx, k, lang, thing, property.shape)? else {
                return Ok(None);
            };
            computed = Some((id, vars));
            (value, false)
        } else if property.shape == Shape::Items {
            let things = k.entity_objects(thing, property.predicate)?;
            let found = names(k, &things, lang)?;
            // The one thing answered (the capital, the birthplace), for a
            // follow-up about it; not an occupation, which is no thing to
            // ask about.
            if let ([one], [name]) = (things.as_slice(), found.as_slice())
                && property.name != "occupation"
                && one != thing
            {
                answered = Some((one.clone(), name.clone()));
            }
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
        let (computed_id, extra) = computed.unzip();
        let id: &'static str = computed_id.unwrap_or(match (property.name, many) {
            ("capital", true) => "capital_many",
            ("currency", true) => "currency_many",
            ("official_language", true) => "official_language_many",
            (name, _) => name,
        });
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
        remember_fact(cx, thing, &name, property, answered);
        let mut message = Message::new(id)
            .var("subject", subject.clone())
            .var("Subject", capitalise(&subject))
            .var("of_subject", of_subject)
            .var("where", place)
            .var("value", value)
            .var("year", year);
        for (name, value) in extra.unwrap_or_default() {
            message = message.var(name, value);
        }
        Ok(Some(SkillResult::Answer(message)))
    }

    /// Remembers, for follow-ups, the thing a fact was about, then the
    /// one thing it answered (the capital, the birthplace).
    fn remember_fact(
        cx: &mut Context<'_>,
        thing: &ConceptId,
        name: &str,
        property: &Property,
        answered: Option<(ConceptId, String)>,
    ) {
        cx.remember_entity(talos_core::Entity {
            concept: thing.as_str().to_owned(),
            name: name.to_owned(),
            intent: property.intent.to_owned(),
            property: Some(property.name.to_owned()),
        });
        if let Some((one, name)) = answered {
            cx.remember_entity(talos_core::Entity {
                concept: one.as_str().to_owned(),
                name,
                intent: property.intent.to_owned(),
                property: None,
            });
        }
    }

    /// Whether a thing has a date of birth or an occupation.
    pub(super) fn is_person(cx: &Context<'_>, thing: &ConceptId) -> bool {
        store(cx).is_some_and(|k| {
            k.entity_literals(thing, "born_on").is_ok_and(|v| !v.is_empty())
                || k.entity_objects(thing, "occupation").is_ok_and(|v| !v.is_empty())
        })
    }

    /// The record of the most popular thing a name names (any reading).
    pub(super) fn record_named(cx: &mut Context<'_>, lang: Lang, name: &str) -> Result<Option<String>, Error> {
        let Some(k) = store(cx) else {
            return Ok(None);
        };
        let Some((_, thing)) = candidates(k, name, &|_| Ok(true))?.into_iter().next() else {
            return Ok(None);
        };
        record_of(cx, lang, &thing)
    }

    /// What the pack holds about a thing, as labelled facts: what it is
    /// told by the facts it has (a person, a work, an element, a language,
    /// a country, a river, a place), never a sentence that needs its
    /// gender. Remembered for follow-ups.
    pub(super) fn record_of(cx: &mut Context<'_>, lang: Lang, thing: &ConceptId) -> Result<Option<String>, Error> {
        let Some(k) = store(cx) else {
            return Ok(None);
        };
        let Some(name) = k.entity_name(thing, lang)? else {
            return Ok(None);
        };
        let and = piece(cx, SKILL, lang, "word_and", &[]);
        let literal = |p: &str| -> Result<Option<String>, Error> { Ok(k.entity_literals(thing, p)?.into_iter().next()) };
        let named = |p: &str, most: usize| -> Result<Vec<String>, Error> {
            let ids: Vec<ConceptId> = k.entity_objects(thing, p)?.into_iter().filter(|o| o != thing).take(most).collect();
            names(k, &ids, lang)
        };
        let year: String = k.entities_version().map_or_default(|v| v.chars().take(4).collect());
        let count = |raw: &str| written(cx, raw, Shape::Count, lang);
        let mut paren = String::new();
        let mut lines: Vec<String> = Vec::new();
        let mut line = |id: &str, vars: &[(&str, &str)]| lines.push(piece(cx, SKILL, lang, id, vars));
        let born_on = literal("born_on")?;
        let occupations = named("occupation", 3)?;
        if born_on.is_some() || !occupations.is_empty() {
            let side = |place: Vec<String>, date: Option<String>| -> String {
                let date = date.and_then(|d| when(cx, &d, lang)).map(|d| bare_date(&d));
                [place.into_iter().next(), date].into_iter().flatten().collect::<Vec<_>>().join(", ")
            };
            let born = side(named("born_in", 1)?, born_on);
            let died = side(named("died_in", 1)?, literal("died_on")?);
            paren = match (born.is_empty(), died.is_empty()) {
                (_, false) => format!(" ({born} – {died})"),
                (false, true) => format!(" ({born})"),
                (true, true) => String::new(),
            };
            if !occupations.is_empty() {
                line("d_occupation", &[("list", &join(&occupations, &and))]);
            }
            let nationality = named("nationality", 3)?;
            if !nationality.is_empty() {
                line("d_nationality", &[("list", &join(&nationality, &and))]);
            }
        } else if let Some((id, people)) = {
            let directors = named("directed_by", 3)?;
            if directors.is_empty() {
                let authors = named("written_by", 3)?;
                (!authors.is_empty()).then_some(("d_work", authors))
            } else {
                Some(("d_film", directors))
            }
        } {
            if let Some(y) = literal("published")?.and_then(|d| year_of(&d)) {
                paren = format!(" ({y})");
            }
            line(id, &[("people", &join(&people, &and))]);
        } else if let Some(symbol) = literal("symbol")? {
            let z = literal("atomic_number")?.and_then(|z| written(cx, &z, Shape::Text, lang)).unwrap_or_default();
            line("d_element", &[("symbol", &symbol), ("z", &z)]);
        } else if let Some(speakers) = literal("speakers")?.and_then(|n| count(&n)) {
            line("d_language", &[("n", &speakers), ("year", &year)]);
        } else {
            let Some(found) = place_lines(cx, k, lang, thing)? else {
                return Ok(None);
            };
            lines.extend(found);
        }
        if lines.is_empty() && paren.is_empty() {
            return Ok(None);
        }
        cx.remember_entity(talos_core::Entity {
            concept: thing.as_str().to_owned(),
            name: name.clone(),
            intent: "wikipedia.about".to_owned(),
            property: None,
        });
        let mut text = format!("{}{paren}.", capitalise(&name));
        for l in lines {
            text.push(' ');
            text.push_str(&capitalise(l.trim_end_matches('.')));
            text.push('.');
        }
        Ok(Some(text))
    }

    /// The labelled facts of a place for its record: a country, a river,
    /// or any other place; `None` when it is none of them.
    fn place_lines(
        cx: &Context<'_>,
        k: &Knowledge,
        lang: Lang,
        thing: &ConceptId,
    ) -> Result<Option<Vec<String>>, Error> {
        let and = piece(cx, SKILL, lang, "word_and", &[]);
        let literal = |p: &str| -> Result<Option<String>, Error> { Ok(k.entity_literals(thing, p)?.into_iter().next()) };
        let named = |p: &str, most: usize| -> Result<Vec<String>, Error> {
            let ids: Vec<ConceptId> = k.entity_objects(thing, p)?.into_iter().filter(|o| o != thing).take(most).collect();
            names(k, &ids, lang)
        };
        let year: String = k.entities_version().map_or_default(|v| v.chars().take(4).collect());
        let count = |raw: &str| written(cx, raw, Shape::Count, lang);
        let mut lines: Vec<String> = Vec::new();
        let mut line = |id: &str, vars: &[(&str, &str)]| lines.push(piece(cx, SKILL, lang, id, vars));
        if !named("capital", 1)?.is_empty() && !named("currency", 1)?.is_empty() {
            let continent = named("continent", 2)?;
            if continent.is_empty() {
                line("d_country_bare", &[]);
            } else {
                line("d_country", &[("continent", &join(&continent, &and))]);
            }
            line("d_capital", &[("name", &join(&named("capital", 2)?, &and))]);
            if let Some(n) = literal("population")?.and_then(|n| count(&n)) {
                line("d_population", &[("n", &n), ("year", &year)]);
            }
        } else if literal("length")?.is_some() || !named("mouth", 1)?.is_empty() {
            let countries = named("country", 3)?;
            if countries.is_empty() {
                line("d_river_bare", &[]);
            } else {
                line("d_river", &[("country", &join(&countries, &and))]);
            }
            if let Some(km) = literal("length")?.and_then(|m| written(cx, &m, Shape::Length, lang)) {
                line("d_length", &[("n", &km)]);
            }
            if let Some(mouth) = named("mouth", 1)?.into_iter().next() {
                let mouth = if lang == Lang::En { the(&mouth) } else { with_article(&mouth, lang) };
                line("d_mouth", &[("name", &mouth)]);
            }
        } else {
            let mut places = named("located_in", 1)?;
            for country in named("country", 1)? {
                if !places.contains(&country) {
                    places.push(country);
                }
            }
            if places.is_empty() {
                return Ok(None);
            }
            line("d_place", &[("where", &places.join(", "))]);
            if let Some(n) = literal("population")?.and_then(|n| count(&n)) {
                line("d_population", &[("n", &n), ("year", &year)]);
            }
        }
        Ok(Some(lines))
    }

    /// A date without what leads it in a sentence («el 6 de julio de
    /// 1907» → «6 de julio de 1907», "in 1907" → "1907").
    fn bare_date(date: &str) -> String {
        let mut rest = date.trim();
        loop {
            let next = ["el ", "en ", "on ", "in "]
                .iter()
                .find_map(|lead| rest.strip_prefix(lead));
            match next {
                Some(r) => rest = r,
                None => return rest.to_owned(),
            }
        }
    }

    /// The oldest age a person with no death recorded is taken to be;
    /// beyond it, Wikidata lacks the date (docs/spec/entities.md, age).
    const OLDEST: i64 = 120;

    /// A value computed from others (v0.9): the reply's id, its `value`
    /// and the variables only it reads. `None` when the thing lacks what
    /// the computation needs, or the result makes no sense.
    #[allow(clippy::type_complexity)]
    fn derived(
        cx: &Context<'_>,
        k: &Knowledge,
        lang: Lang,
        thing: &ConceptId,
        shape: Shape,
    ) -> Result<Option<(&'static str, String, Vec<(&'static str, String)>)>, Error> {
        let first = |predicate: &str| -> Result<Option<String>, Error> {
            Ok(k.entity_literals(thing, predicate)?.into_iter().next())
        };
        if shape == Shape::Density {
            let (Some(people), Some(area)) = (first("population")?, first("area")?) else {
                return Ok(None);
            };
            let (Ok(people), Ok(m2)) = (people.parse::<f64>(), area.parse::<f64>()) else {
                return Ok(None);
            };
            let km2 = m2 / 1e6;
            if km2 <= 0.0 || people < 0.0 {
                return Ok(None);
            }
            let density = people / km2;
            return Ok(Some(("density", grouped(density, usize::from(density < 10.0), lang), Vec::new())));
        }
        let now = cx.now().date_or_utc();
        let today = Day {
            ymd: (i64::from(now.year()), i64::from(now.month()), i64::from(now.day())),
            exact: true,
        };
        if shape == Shape::Since {
            let Some(died) = first("died_on")? else {
                return Ok(None);
            };
            let (Some(from), Some(text)) = (Day::read(&died), when(cx, &died, lang)) else {
                return Ok(None);
            };
            let (n, exact) = from.years_to(today);
            return Ok(Some(match n {
                ..0 => return Ok(None),
                0 => ("since_death_new", text.trim_end_matches('.').to_owned(), Vec::new()),
                _ => ("since_death", text, vec![("years", years(cx, lang, n, exact))]),
            }));
        }
        if let Some(born) = first("born_on")? {
            let (Some(from), Some(born_text)) = (Day::read(&born), when(cx, &born, lang)) else {
                return Ok(None);
            };
            if let Some(died) = first("died_on")? {
                let (Some(to), Some(died_text)) = (Day::read(&died), when(cx, &died, lang)) else {
                    return Ok(None);
                };
                let (n, exact) = from.years_to(to);
                if n < 0 {
                    return Ok(None);
                }
                let about = if exact { String::new() } else { piece(cx, SKILL, lang, "p_about", &[]) };
                return Ok(Some((
                    "age_dead",
                    born_text,
                    vec![
                        ("died", died_text),
                        ("n", n.to_string()),
                        ("about", about),
                    ],
                )));
            }
            let (n, exact) = from.years_to(today);
            if !(0..=OLDEST).contains(&n) {
                return Ok(None);
            }
            return Ok(Some((
                "age_alive",
                born_text,
                vec![("years", years(cx, lang, n, exact))],
            )));
        }
        let Some(published) = first("published")? else {
            return Ok(None);
        };
        let (Some(from), Some(text)) = (Day::read(&published), when(cx, &published, lang)) else {
            return Ok(None);
        };
        // A date is followed by more of the sentence («salió en 399 a. C.,
        // hace…»), except where it ends it.
        let (n, exact) = from.years_to(today);
        Ok(Some(match n {
            ..0 => return Ok(None),
            0 => ("age_work_new", text.trim_end_matches('.').to_owned(), Vec::new()),
            _ => ("age_work", text, vec![("years", years(cx, lang, n, exact))]),
        }))
    }

    /// A count of years as the reply writes it: «13 años», «un año»,
    /// «unos 13 años» when a date was a year alone.
    fn years(cx: &Context<'_>, lang: Lang, n: i64, exact: bool) -> String {
        let n_text = n.to_string();
        let id = match (exact, n) {
            (false, _) => "p_years_about",
            (true, 1) => "p_years_one",
            _ => "p_years",
        };
        piece(cx, SKILL, lang, id, &[("n", &n_text)])
    }

    /// A date as a reply writes it ([`date`]), or a bare year («2014»).
    fn when(cx: &Context<'_>, raw: &str, lang: Lang) -> Option<String> {
        date(cx, raw, lang).or_else(|| {
            let year = year_of(raw)?;
            Some(piece(cx, SKILL, lang, "p_year_only", &[("year", &year)]))
        })
    }

    /// A day as Wikidata stores it, the year numbered as astronomers do;
    /// `exact` unless it is a year alone (1 January, or no month).
    #[derive(Debug, Clone, Copy)]
    struct Day {
        ymd: (i64, i64, i64),
        exact: bool,
    }

    impl Day {
        fn read(raw: &str) -> Option<Self> {
            let (minus, rest) = raw.strip_prefix('-').map_or((false, raw), |r| (true, r));
            let mut parts = rest.get(..rest.len().min(10))?.split('-');
            let year: i64 = parts.next()?.parse().ok()?;
            let year = if minus { -year } else { year };
            let month: i64 = parts.next().and_then(|m| m.parse().ok()).unwrap_or(1);
            let day: i64 = parts.next().and_then(|d| d.parse().ok()).unwrap_or(1);
            Some(Self {
                ymd: (year, month, day),
                exact: (month, day) != (1, 1),
            })
        }

        /// Whole years from this day to `later`, and whether that is
        /// exact (both days known).
        fn years_to(self, later: Self) -> (i64, bool) {
            let (y0, m0, d0) = self.ymd;
            let (y1, m1, d1) = later.ymd;
            let exact = self.exact && later.exact;
            let mut n = y1 - y0;
            if exact && (m1, d1) < (m0, d0) {
                n -= 1;
            }
            (n, exact)
        }
    }

    /// One inverse question: the things whose `predicate` points at the
    /// thing named, or whose value is the one typed.
    #[derive(Debug)]
    pub(super) struct Inverse {
        name: &'static str,
        predicate: &'static str,
        /// A value typed («Fe», 26), not a thing named.
        literal: bool,
    }

    const INVERSES: &[Inverse] = &[
        Inverse { name: "currency", predicate: "currency", literal: false },
        Inverse { name: "official_language", predicate: "official_language", literal: false },
        Inverse { name: "mouth", predicate: "mouth", literal: false },
        Inverse { name: "symbol", predicate: "symbol", literal: true },
        Inverse { name: "atomic_number", predicate: "atomic_number", literal: true },
    ];

    /// The inverse question a `property` slot names.
    pub(super) fn inverse_property(name: &str) -> Option<&'static Inverse> {
        INVERSES.iter().find(|i| i.name == name)
    }

    /// How many things an inverse answer names before "and N more".
    const INVERSE_LISTED: usize = 8;

    /// The things whose claim points at `object` (the countries that use
    /// the euro, most popular first, [`INVERSE_LISTED`] and how many more),
    /// or the element a symbol or an atomic number is. A name the pack
    /// does not hold as such is said to be unknown; on a loose rule («¿dónde
    /// se habla X?»), declined.
    pub(super) fn answer_inverse(
        cx: &mut Context<'_>,
        lang: Lang,
        object: &str,
        inverse: &Inverse,
        loose: bool,
    ) -> Result<SkillResult, Error> {
        let Some(k) = store(cx) else {
            return Ok(SkillResult::Unable(Message::new("no_pack")));
        };
        let unknown_id: &'static str = match inverse.name {
            "currency" => "unknown_inverse_currency",
            "official_language" => "unknown_inverse_official_language",
            "mouth" => "unknown_inverse_mouth",
            "symbol" => "unknown_inverse_symbol",
            _ => "unknown_inverse_atomic_number",
        };
        let unknown = |loose: bool| {
            if loose {
                SkillResult::Decline
            } else {
                SkillResult::Unable(Message::new(unknown_id).var("object", object.trim()))
            }
        };
        if inverse.literal {
            return answer_element(cx, k, lang, object, inverse).map(|r| r.unwrap_or_else(|| unknown(loose)));
        }
        let has = |thing: &ConceptId| -> Result<bool, Error> {
            Ok(!k.entity_subjects(thing, inverse.predicate)?.is_empty())
        };
        // «el Mediterráneo» is the pack's «mar Mediterráneo».
        let mut found = candidates(k, object, &has)?;
        if found.is_empty() && inverse.name == "mouth" {
            let bare = readings(object).pop().unwrap_or_default();
            for lead in ["mar ", "océano ", "lago ", "río "] {
                found = candidates(k, &format!("{lead}{bare}"), &has)?;
                if !found.is_empty() {
                    break;
                }
            }
        }
        let Some((_, thing)) = found.into_iter().next() else {
            return Ok(unknown(loose));
        };
        let Some(name) = k.entity_name(&thing, lang)? else {
            return Ok(unknown(loose));
        };
        let subjects = k.entity_subjects(&thing, inverse.predicate)?;
        let mut listed: Vec<String> = Vec::new();
        let mut counted = 0usize;
        for subject in &subjects {
            let Some(found) = k.entity_name(subject, lang)? else {
                continue;
            };
            counted += 1;
            if listed.len() < INVERSE_LISTED {
                // «Río Litani» is a river called Litani.
                let found = found
                    .strip_prefix("Río ")
                    .map_or_else(|| found.clone(), |rest| format!("río {rest}"));
                let found = match (inverse.name, lang) {
                    ("mouth", Lang::Es) if !found.chars().next().is_some_and(char::is_lowercase) => {
                        format!("el {found}")
                    }
                    _ => with_article(&found, lang),
                };
                listed.push(found);
            }
        }
        if listed.is_empty() {
            return Ok(unknown(loose));
        }
        if counted > listed.len() {
            let more = (counted - listed.len()).to_string();
            listed.push(piece(cx, SKILL, lang, "p_more", &[("n", &more)]));
        }
        let and = piece(cx, SKILL, lang, "word_and", &[]);
        // «Euro» is a common noun: «el euro», "the euro"; so is a language
        // in Spanish («el portugués»).
        let name = match (inverse.name, lang) {
            ("currency", _) | ("official_language", Lang::Es) => lowercase_first(&name),
            _ => name,
        };
        let object_name = match (inverse.name, lang) {
            ("mouth", Lang::En) => the(&name),
            (_, Lang::En) if name.chars().next().is_some_and(char::is_lowercase) => {
                format!("the {name}")
            }
            _ => with_article(&name, lang),
        };
        let id: &'static str = match inverse.name {
            "currency" => "inverse_currency",
            "official_language" => "inverse_official_language",
            _ => "inverse_mouth",
        };
        cx.report("object", Value::Text(name));
        Ok(SkillResult::Answer(
            Message::new(id)
                .var("object", object_name.clone())
                .var("Object", capitalise(&object_name))
                .var("list", join(&listed, &and)),
        ))
    }

    /// The element whose symbol («Fe») or atomic number (26) was typed.
    fn answer_element(
        cx: &mut Context<'_>,
        k: &Knowledge,
        lang: Lang,
        typed: &str,
        inverse: &Inverse,
    ) -> Result<Option<SkillResult>, Error> {
        let typed = typed.trim();
        let values: Vec<String> = if inverse.name == "atomic_number" {
            let Ok(n) = typed.parse::<u32>() else {
                return Ok(None);
            };
            vec![n.to_string(), format!("{n}.0")]
        } else {
            vec![typed.to_owned()]
        };
        for value in &values {
            for thing in k.entities_with_literal(inverse.predicate, value)? {
                let Some(name) = k.entity_name(&thing, lang)? else {
                    continue;
                };
                let subject = with_article(&name, lang);
                let shown = if inverse.name == "symbol" {
                    k.entity_literals(&thing, "symbol")?
                        .into_iter()
                        .find(|s| s.eq_ignore_ascii_case(typed))
                        .unwrap_or_else(|| typed.to_owned())
                } else {
                    values[0].clone()
                };
                let id = if inverse.name == "symbol" {
                    "inverse_symbol"
                } else {
                    "inverse_atomic_number"
                };
                cx.report("object", Value::Text(shown.clone()));
                cx.remember_entity(talos_core::Entity {
                    concept: thing.as_str().to_owned(),
                    name: name.clone(),
                    intent: "entities.element".to_owned(),
                    property: Some(inverse.name.to_owned()),
                });
                return Ok(Some(SkillResult::Answer(
                    Message::new(id)
                        .var("value", shown)
                        .var("subject", subject.clone())
                        .var("of_subject", of(&subject, lang)),
                )));
            }
        }
        Ok(None)
    }

    /// The figure a comparison is about: a property of the table that has
    /// an order.
    pub(super) fn compare_property(name: &str) -> Option<&'static Property> {
        PROPERTIES.iter().find(|p| {
            p.name == name && matches!(name, "population" | "area" | "elevation" | "length" | "born_on")
        })
    }

    /// «Euro» as «euro»; a name in capitals («CFA») is kept.
    fn lowercase_first(name: &str) -> String {
        let mut chars = name.chars();
        match (chars.next(), chars.next()) {
            (Some(first), Some(second)) if first.is_uppercase() && !second.is_uppercase() => {
                first.to_lowercase().chain(name.chars().skip(1)).collect()
            }
            _ => name.to_owned(),
        }
    }

    /// One side of a comparison: the thing's name as a reply writes it,
    /// its value as written (with its unit), and the value to order by.
    struct Side {
        name: String,
        /// As a comparison writes it: with its unit, but a count bare
        /// (the reply says what is counted).
        shown: String,
        /// Alone, as the side of a comparison that cannot be made: with
        /// what it counts, or "born" before a date.
        alone: String,
        order: (i64, i64, i64),
        exact: f64,
    }

    /// A date as numbers to order by: year (negative before year 1), month,
    /// day.
    fn date_order(raw: &str) -> Option<(i64, i64, i64)> {
        let (minus, rest) = raw.strip_prefix('-').map_or((false, raw), |r| (true, r));
        let mut parts = rest.get(..10)?.split('-');
        let year: i64 = parts.next()?.parse().ok()?;
        let month: i64 = parts.next()?.parse().ok()?;
        let day: i64 = parts.next()?.parse().ok()?;
        Some((if minus { -year } else { year }, month, day))
    }

    /// The side of a comparison a typed name is: the most popular thing of
    /// the name that has the figure. `Ok(None)` when none has it.
    fn side(
        cx: &Context<'_>,
        k: &Knowledge,
        lang: Lang,
        typed: &str,
        property: &Property,
    ) -> Result<Option<Side>, Error> {
        let has = |thing: &ConceptId| holds(k, thing, property);
        for (_, thing) in candidates(k, typed, &has)? {
            let Some(raw) = k.entity_literals(&thing, property.predicate)?.into_iter().next() else {
                continue;
            };
            let (Some(text), Some(name)) =
                (written(cx, &raw, property.shape, lang), k.entity_name(&thing, lang)?)
            else {
                continue;
            };
            let (order, exact) = if property.shape == Shape::Date {
                let Some(order) = date_order(&raw) else {
                    continue;
                };
                (order, 0.0)
            } else {
                let Ok(n) = raw.parse::<f64>() else {
                    continue;
                };
                ((0, 0, 0), n)
            };
            let text = text.trim_end_matches('.').to_owned();
            let unit = match property.name {
                "population" => Some("p_population"),
                "area" => Some("p_area"),
                "length" => Some("p_length"),
                "elevation" => Some("p_elevation"),
                _ => None,
            };
            let with_unit =
                unit.map_or_else(|| text.clone(), |id| piece(cx, SKILL, lang, id, &[("n", &text)]));
            let alone = if property.shape == Shape::Date {
                piece(cx, SKILL, lang, "p_born", &[("n", &text)])
            } else {
                with_unit.clone()
            };
            let shown = if property.name == "population" { text } else { with_unit };
            let river = property.name == "length";
            let name = match lang {
                Lang::Es if river && !name.chars().next().is_some_and(char::is_lowercase) => {
                    format!("el {name}")
                }
                Lang::En if river => the(&name),
                _ => with_article(&name, lang),
            };
            return Ok(Some(Side {
                name,
                shown,
                alone,
                order,
                exact,
            }));
        }
        Ok(None)
    }

    /// One figure of two things: both values, which is more (or which was
    /// born first, or last when `later`), a tie said as one; a side the
    /// pack holds without the figure is named. Neither side with the
    /// figure, or a side the pack does not hold at all, is not this
    /// skill's.
    #[allow(clippy::many_single_char_names, reason = "the two sides, as the slots name them")]
    pub(super) fn answer_compare(
        cx: &mut Context<'_>,
        lang: Lang,
        a: &str,
        b: &str,
        property: &Property,
        later: bool,
    ) -> Result<SkillResult, Error> {
        let Some(k) = store(cx) else {
            return Ok(SkillResult::Unable(Message::new("no_pack")));
        };
        let left = side(cx, k, lang, a, property)?;
        let right = side(cx, k, lang, b, property)?;
        let (left, right) = match (left, right) {
            (Some(l), Some(r)) => (l, r),
            // A side the pack holds without the figure is named; a name it
            // does not hold at all may not be a thing (a feeling, "you").
            (Some(known), None) if held(cx, b) => return Ok(unknown_side(b, known)),
            (None, Some(known)) if held(cx, a) => return Ok(unknown_side(a, known)),
            // Neither has the figure («¿qué es más grande, el amor o el
            // miedo?»), or one is not a thing: not about the pack's things.
            _ => return Ok(SkillResult::Decline),
        };
        cx.report("a", Value::Text(left.name.clone()));
        cx.report("b", Value::Text(right.name.clone()));
        let year: String = k
            .entities_version()
            .map_or_default(|v| v.chars().take(4).collect());
        let dated = property.shape == Shape::Date;
        let same = if dated {
            left.order == right.order
        } else {
            (left.exact - right.exact).abs() < f64::EPSILON
        };
        if same {
            let id = if dated { "compare_same_born" } else { "compare_same" };
            return Ok(SkillResult::Answer(
                Message::new(id)
                    .var("A", capitalise(&left.name))
                    .var("b", right.name)
                    .var("va", left.shown),
            ));
        }
        // The winner first: the larger figure; the earlier birth, or the
        // later when that is what was asked.
        let left_first = if dated {
            (left.order < right.order) != later
        } else {
            left.exact > right.exact
        };
        let (first, second) = if left_first { (left, right) } else { (right, left) };
        let id: &'static str = match property.name {
            "population" => "compare_population",
            "area" => "compare_area",
            "elevation" => "compare_elevation",
            "length" => "compare_length",
            _ if later => "compare_born_later",
            _ => "compare_born_on",
        };
        Ok(SkillResult::Answer(
            Message::new(id)
                .var("A", capitalise(&first.name))
                .var("a", first.name)
                .var("b", second.name)
                .var("va", first.shown)
                .var("vb", second.shown)
                .var("year", year),
        ))
    }

    /// A comparison with one side the pack has no figure for: named, and
    /// the other's given.
    fn unknown_side(missing: &str, known: Side) -> SkillResult {
        SkillResult::Unable(
            Message::new("compare_unknown")
                .var("missing", missing.trim())
                .var("other", known.name.clone())
                .var("Other", capitalise(&known.name))
                .var("value", known.alone),
        )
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
            Shape::Items | Shape::Age | Shape::Density | Shape::Since => None,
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

        #[test]
        fn inverse_and_comparison_helpers() {
            assert_eq!(lowercase_first("Euro"), "euro");
            assert_eq!(lowercase_first("CFA"), "CFA");
            assert_eq!(date_order("1907-07-06T00:00:00Z"), Some((1907, 7, 6)));
            assert!(date_order("-0383-01-01T00:00:00Z") < date_order("0001-01-01T00:00:00Z"));
            assert!(chosen("wd:Q44210", "entities.figure").is_some());
            assert!(chosen("Córdoba", "entities.figure").is_none());
            assert!(chosen("nota: leche", "entities.figure").is_none());
        }
    }
}

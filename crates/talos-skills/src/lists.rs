//! `lists` and `notes`: the user's lists («la lista de la compra») and
//! notes, kept with the preferences and shared by every conversation
//! (docs/spec/state.md, lists and notes; ADR 0020).
//!
//! The handlers read what is kept from `cx.lists()` and `cx.notes()`, as of
//! the turn's start, decide the reply from it, and ask the engine for each
//! change with `cx.change_list(…)`; the engine applies it after an answer
//! and writes only when something changed. So a duplicate, an item that is
//! not there or a "no" writes nothing. A classifier's guess never writes:
//! what it reads as the items of "me hace falta leche, apúntala" is not
//! worth asking about, so the handler declines it (DESIGN.md section 11).

use talos_core::{
    Call, Context, Expectation, Lang, List, ListChange, MAX_ITEM_CHARS, MAX_ITEMS, MAX_LISTS,
    MAX_NOTE_CHARS, MAX_NOTES, Message, Skill, SkillResult, Value,
};

use crate::dict::{capitalise, join, piece, unquote};

const LISTS: &str = "lists";
const NOTES: &str = "notes";

/// The most items or notes read back; the rest are counted.
const READ_BACK: usize = 20;

/// The `lists` handler.
#[derive(Debug, Default)]
pub(crate) struct Lists;

/// The `notes` handler.
#[derive(Debug, Default)]
pub(crate) struct Notes;

const LIST_REPLIES: &[&str] = &[
    "added",
    "added_some",
    "already",
    "full",
    "too_long",
    "too_many_lists",
    "ask_add",
    "declined",
    "removed",
    "removed_some",
    "not_there",
    "no_list",
    "ask_remove",
    "show",
    "empty",
    "clear_ask",
    "cleared",
    "which",
    "which_none",
    "p_already_one",
    "p_already_many",
    "p_missing_one",
    "p_missing_many",
    "p_things_one",
    "p_things",
    "p_lists_one",
    "p_lists",
    "p_entry",
    "p_more",
    "word_and",
    "word_default",
];

const NOTE_REPLIES: &[&str] = &[
    "noted",
    "full",
    "too_long",
    "ask_text",
    "declined",
    "notes",
    "none",
    "removed",
    "missing",
    "ask_number",
    "all_ask",
    "all_removed",
    "p_one",
    "p_many",
    "p_note",
    "p_more",
];

impl Skill for Lists {
    fn id(&self) -> &'static str {
        LISTS
    }

    fn replies(&self) -> &'static [&'static str] {
        LIST_REPLIES
    }

    fn handle(&self, cx: &mut Context<'_>, call: &Call<'_>) -> SkillResult {
        match call.intent.as_str() {
            "lists.add" => add(cx, call),
            "lists.remove" => remove(cx, call),
            "lists.show" => show(cx, call),
            "lists.clear" => clear(cx, call),
            "lists.which" => which(cx, call.lang),
            _ => SkillResult::Decline,
        }
    }
}

impl Skill for Notes {
    fn id(&self) -> &'static str {
        NOTES
    }

    fn replies(&self) -> &'static [&'static str] {
        NOTE_REPLIES
    }

    fn handle(&self, cx: &mut Context<'_>, call: &Call<'_>) -> SkillResult {
        match call.intent.as_str() {
            "notes.add" => note(cx, call),
            "notes.show" => notes(cx, call.lang),
            "notes.remove" => unnote(cx, call),
            _ => SkillResult::Decline,
        }
    }
}

fn text<'a>(call: &'a Call<'_>, name: &str) -> Option<&'a str> {
    call.slots
        .get(name)
        .and_then(Value::as_text)
        .filter(|t| !t.trim().is_empty())
}

fn confirm(call: &Call<'_>) -> Option<bool> {
    call.slots.get("confirm").and_then(Value::as_confirm)
}


/// Words that join items: «y», «e», "and", "&".
const JOINERS: &[&str] = &["y", "e", "and", "&"];

/// Articles an item may be named with and is kept without («quita *la*
/// leche» is «leche»). The indefinite ones stay: «un kilo de harina».
const ARTICLES: &[&str] = &["el", "la", "los", "las", "the"];

/// The items of a request: split on commas, semicolons and the joining
/// words, each without its definite article and edge punctuation; the
/// same item twice is kept once.
fn items(text: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for part in text.split([',', ';']) {
        let mut current: Vec<&str> = Vec::new();
        let mut pieces: Vec<String> = Vec::new();
        for word in part.split_whitespace() {
            if JOINERS.contains(&word.to_lowercase().as_str()) && !current.is_empty() {
                pieces.push(current.join(" "));
                current.clear();
            } else {
                current.push(word);
            }
        }
        if !current.is_empty() {
            pieces.push(current.join(" "));
        }
        for piece in pieces {
            let piece = unquote(&piece);
            let piece = match piece.split_once(' ') {
                Some((first, rest)) if ARTICLES.contains(&first.to_lowercase().as_str()) => {
                    rest.trim().to_owned()
                }
                _ => piece,
            };
            if !piece.is_empty() && !out.iter().any(|o| List::key(o) == List::key(&piece)) {
                out.push(piece);
            }
        }
    }
    out
}

/// The list a request is about: the one named (as it is kept, when it
/// exists); with none named, the only list there is, else the default
/// list of the conversation's language, or the other language's default
/// when only that one exists.
fn list_name(cx: &Context<'_>, call: &Call<'_>) -> String {
    if let Some(named) = text(call, "list").map(unquote) {
        return cx
            .lists()
            .iter()
            .find(|l| List::key(&l.name) == List::key(&named))
            .map_or(named, |l| l.name.clone());
    }
    if let [only] = cx.lists() {
        return only.name.clone();
    }
    let default = piece(cx, LISTS, call.lang, "word_default", &[]);
    let other = piece(cx, LISTS, call.lang.other(), "word_default", &[]);
    let exists = |name: &str| {
        cx.lists()
            .iter()
            .find(|l| List::key(&l.name) == List::key(name))
            .map(|l| l.name.clone())
    };
    exists(&default).or_else(|| exists(&other)).unwrap_or(default)
}

fn find<'a>(cx: &Context<'a>, name: &str) -> Option<&'a List> {
    cx.lists()
        .iter()
        .find(|l| List::key(&l.name) == List::key(name))
}

fn listed(cx: &Context<'_>, lang: Lang, items: &[String]) -> String {
    join(items, &piece(cx, LISTS, lang, "word_and", &[]))
}

/// "5 cosas", "1 item".
fn things(cx: &Context<'_>, skill: &str, lang: Lang, n: usize, one: &str, many: &str) -> String {
    if n == 1 {
        piece(cx, skill, lang, one, &[])
    } else {
        piece(cx, skill, lang, many, &[("n", &n.to_string())])
    }
}

fn add(cx: &mut Context<'_>, call: &Call<'_>) -> SkillResult {
    // A guess never writes (see the module documentation).
    if cx.guessed() {
        return SkillResult::Decline;
    }
    let lang = call.lang;
    let list = list_name(cx, call);
    cx.report("list", Value::Text(list.clone()));
    if confirm(call) == Some(false) {
        return SkillResult::Answer(Message::new("declined"));
    }
    let wanted = text(call, "items").map_or_else(Vec::new, items);
    if wanted.is_empty() {
        return SkillResult::Ask(Expectation::slot("items"), Message::new("ask_add"));
    }
    if wanted.iter().any(|i| i.chars().count() > MAX_ITEM_CHARS) {
        return SkillResult::Unable(
            Message::new("too_long").var("max", MAX_ITEM_CHARS.to_string()),
        );
    }
    let existing = find(cx, &list);
    if existing.is_none() && cx.lists().len() >= MAX_LISTS {
        return SkillResult::Unable(
            Message::new("too_many_lists")
                .var("max", MAX_LISTS.to_string())
                .var("list", list),
        );
    }
    let (already, new): (Vec<String>, Vec<String>) = wanted
        .into_iter()
        .partition(|i| existing.is_some_and(|l| l.item(i).is_some()));
    if new.is_empty() {
        let items = listed(cx, lang, &already);
        cx.report("items", Value::Text(items.clone()));
        return SkillResult::Answer(Message::new("already").var("list", list).var("items", items));
    }
    let room = MAX_ITEMS - existing.map_or(0, |l| l.items.len()).min(MAX_ITEMS);
    let items = listed(cx, lang, &new);
    cx.report("items", Value::Text(items.clone()));
    if new.len() > room {
        return SkillResult::Unable(
            Message::new("full")
                .var("list", list)
                .var("max", MAX_ITEMS.to_string())
                .var("items", items),
        );
    }
    cx.change_list(ListChange::Add {
        list: list.clone(),
        items: new,
    });
    if already.is_empty() {
        return SkillResult::Answer(Message::new("added").var("list", list).var("items", items));
    }
    let id = if already.len() == 1 {
        "p_already_one"
    } else {
        "p_already_many"
    };
    let already = capitalise(&piece(
        cx,
        LISTS,
        lang,
        id,
        &[("items", &listed(cx, lang, &already))],
    ));
    SkillResult::Answer(
        Message::new("added_some")
            .var("list", list)
            .var("items", items)
            .var("already", already),
    )
}

fn remove(cx: &mut Context<'_>, call: &Call<'_>) -> SkillResult {
    // A guess never writes (see the module documentation).
    if cx.guessed() {
        return SkillResult::Decline;
    }
    let lang = call.lang;
    let list = list_name(cx, call);
    cx.report("list", Value::Text(list.clone()));
    if confirm(call) == Some(false) {
        return SkillResult::Answer(Message::new("declined"));
    }
    let wanted = text(call, "items").map_or_else(Vec::new, items);
    // «borra la lista de la compra» read as removing «la lista»: clearing.
    if wanted
        .iter()
        .any(|i| ["lista", "toda la lista", "list", "whole list"].contains(&List::key(i).as_str()))
    {
        return SkillResult::Decline;
    }
    if wanted.is_empty() {
        return SkillResult::Ask(Expectation::slot("items"), Message::new("ask_remove"));
    }
    let Some(existing) = find(cx, &list) else {
        return SkillResult::Answer(Message::new("no_list").var("list", list));
    };
    // As kept: «Leche» is removed when «leche» is asked.
    let (there, missing): (Vec<String>, Vec<String>) = wanted
        .into_iter()
        .map(|i| existing.item(&i).map_or(i, |kept| kept.text.clone()))
        .partition(|i| existing.item(i).is_some());
    if there.is_empty() {
        let items = listed(cx, lang, &missing);
        cx.report("items", Value::Text(items.clone()));
        return SkillResult::Answer(
            Message::new("not_there").var("list", list).var("items", items),
        );
    }
    let items = listed(cx, lang, &there);
    cx.report("items", Value::Text(items.clone()));
    cx.change_list(ListChange::Remove {
        list: list.clone(),
        items: there,
    });
    if missing.is_empty() {
        return SkillResult::Answer(Message::new("removed").var("list", list).var("items", items));
    }
    let id = if missing.len() == 1 {
        "p_missing_one"
    } else {
        "p_missing_many"
    };
    let missing = capitalise(&piece(
        cx,
        LISTS,
        lang,
        id,
        &[("items", &listed(cx, lang, &missing))],
    ));
    SkillResult::Answer(
        Message::new("removed_some")
            .var("list", list)
            .var("items", items)
            .var("missing", missing),
    )
}

/// The first [`READ_BACK`] texts, then how many more.
fn read_back(cx: &Context<'_>, skill: &str, lang: Lang, texts: Vec<String>) -> Vec<String> {
    let more = texts.len().saturating_sub(READ_BACK);
    let mut shown: Vec<String> = texts.into_iter().take(READ_BACK).collect();
    if more > 0 {
        shown.push(piece(cx, skill, lang, "p_more", &[("n", &more.to_string())]));
    }
    shown
}

fn show(cx: &mut Context<'_>, call: &Call<'_>) -> SkillResult {
    let lang = call.lang;
    let list = list_name(cx, call);
    cx.report("list", Value::Text(list.clone()));
    let Some(existing) = find(cx, &list) else {
        return SkillResult::Answer(Message::new("empty").var("list", list));
    };
    let texts: Vec<String> = existing.items.iter().map(|i| i.text.clone()).collect();
    let count = things(cx, LISTS, lang, texts.len(), "p_things_one", "p_things");
    let shown = read_back(cx, LISTS, lang, texts);
    SkillResult::Answer(
        Message::new("show")
            .var("list", existing.name.clone())
            .var("count", count)
            .var("items", listed(cx, lang, &shown)),
    )
}

fn clear(cx: &mut Context<'_>, call: &Call<'_>) -> SkillResult {
    let lang = call.lang;

    // "delete eggs from list": a removal, not a list named «eggs from».
    if text(call, "list").is_some_and(|l| {
        l.split_whitespace()
            .any(|w| ["from", "off", "de", "del"].contains(&w.to_lowercase().as_str()))
    }) {
        return SkillResult::Decline;
    }
    let list = list_name(cx, call);
    cx.report("list", Value::Text(list.clone()));
    let Some(existing) = find(cx, &list) else {
        // A guess about a list that is not there ("list everything you
        // can do") is not worth an answer.
        if cx.guessed() {
            return SkillResult::Decline;
        }
        return SkillResult::Answer(Message::new("empty").var("list", list));
    };
    // A guess only asks: the yes is what writes.
    match confirm(call) {
        None => {
            let count = things(cx, LISTS, lang, existing.items.len(), "p_things_one", "p_things");
            SkillResult::Ask(
                Expectation::confirm("confirm"),
                Message::new("clear_ask").var("list", list).var("count", count),
            )
        }
        Some(false) => SkillResult::Answer(Message::new("declined")),
        Some(true) => {
            cx.change_list(ListChange::Clear { list: list.clone() });
            SkillResult::Answer(Message::new("cleared").var("list", list))
        }
    }
}

fn which(cx: &mut Context<'_>, lang: Lang) -> SkillResult {
    if cx.lists().is_empty() {
        return SkillResult::Answer(Message::new("which_none"));
    }
    let entries: Vec<String> = cx
        .lists()
        .iter()
        .map(|l| {
            let count = things(cx, LISTS, lang, l.items.len(), "p_things_one", "p_things");
            piece(cx, LISTS, lang, "p_entry", &[("list", &l.name), ("count", &count)])
        })
        .collect();
    let count = things(cx, LISTS, lang, entries.len(), "p_lists_one", "p_lists");
    SkillResult::Answer(
        Message::new("which")
            .var("count", count)
            .var("lists", listed(cx, lang, &entries)),
    )
}

fn note(cx: &mut Context<'_>, call: &Call<'_>) -> SkillResult {
    // A guess never writes (see the module documentation).
    if cx.guessed() {
        return SkillResult::Decline;
    }
    if confirm(call) == Some(false) {
        return SkillResult::Answer(Message::new("declined"));
    }
    let Some(note) = text(call, "text").map(str::trim) else {
        return SkillResult::Ask(Expectation::slot("text"), Message::new("ask_text"));
    };
    let note = note.to_owned();
    if note.chars().count() > MAX_NOTE_CHARS {
        return SkillResult::Unable(
            Message::new("too_long").var("max", MAX_NOTE_CHARS.to_string()),
        );
    }
    if cx.notes().len() >= MAX_NOTES {
        return SkillResult::Unable(Message::new("full").var("max", MAX_NOTES.to_string()));
    }
    cx.change_list(ListChange::Note(note.clone()));
    SkillResult::Answer(Message::new("noted").var("text", note))
}

/// The notes, newest first.
fn newest_first<'a>(cx: &Context<'a>) -> Vec<&'a str> {
    cx.notes().iter().rev().map(|n| n.text.as_str()).collect()
}

fn notes(cx: &mut Context<'_>, lang: Lang) -> SkillResult {
    let all = newest_first(cx);
    if all.is_empty() {
        return SkillResult::Answer(Message::new("none"));
    }
    let count = things(cx, NOTES, lang, all.len(), "p_one", "p_many");
    let numbered: Vec<String> = all
        .iter()
        .enumerate()
        .map(|(i, text)| {
            piece(
                cx,
                NOTES,
                lang,
                "p_note",
                &[("n", &(i + 1).to_string()), ("text", text)],
            )
        })
        .collect();
    let shown = read_back(cx, NOTES, lang, numbered);
    SkillResult::Answer(
        Message::new("notes")
            .var("count", count)
            .var("notes", shown.join("; ")),
    )
}

fn unnote(cx: &mut Context<'_>, call: &Call<'_>) -> SkillResult {
    // A guess never writes (see the module documentation).
    if cx.guessed() {
        return SkillResult::Decline;
    }
    let lang = call.lang;
    let all = newest_first(cx);
    if confirm(call) == Some(false) {
        return SkillResult::Answer(Message::new("declined"));
    }
    if text(call, "pick") == Some("all") {
        if all.is_empty() {
            return SkillResult::Answer(Message::new("none"));
        }
        if confirm(call) != Some(true) {
            let count = things(cx, NOTES, lang, all.len(), "p_one", "p_many");
            return SkillResult::Ask(
                Expectation::confirm("confirm"),
                Message::new("all_ask").var("count", count),
            );
        }
        cx.change_list(ListChange::Unnote(
            all.iter().map(|t| (*t).to_owned()).collect(),
        ));
        return SkillResult::Answer(Message::new("all_removed"));
    }
    let last = (text(call, "pick") == Some("last")).then_some(1);
    let Some(number) = call
        .slots
        .get("number")
        .and_then(Value::as_number)
        .and_then(talos_core::Number::to_i64)
        .or(last)
    else {
        return SkillResult::Ask(Expectation::slot("number"), Message::new("ask_number"));
    };
    let found = usize::try_from(number)
        .ok()
        .and_then(|n| n.checked_sub(1))
        .and_then(|i| all.get(i));
    let Some(found) = found.map(|t| (*t).to_owned()) else {
        if all.is_empty() {
            return SkillResult::Answer(Message::new("none"));
        }
        let count = things(cx, NOTES, lang, all.len(), "p_one", "p_many");
        return SkillResult::Answer(
            Message::new("missing")
                .var("number", number.to_string())
                .var("count", count),
        );
    };
    cx.report("number", Value::Number(talos_core::Number::from_int(number)));
    cx.change_list(ListChange::Unnote(vec![found.clone()]));
    SkillResult::Answer(
        Message::new("removed")
            .var("number", number.to_string())
            .var("text", found),
    )
}

#[cfg(test)]
mod tests {
    use super::items;

    #[test]
    fn items_are_split_and_cleaned() {
        assert_eq!(items("leche y pan"), ["leche", "pan"]);
        assert_eq!(
            items("tomates, cebollas y la sal"),
            ["tomates", "cebollas", "sal"]
        );
        assert_eq!(items("milk, bread and the eggs."), ["milk", "bread", "eggs"]);
        assert_eq!(items("un kilo de harina"), ["un kilo de harina"]);
        assert_eq!(items("Leche y leche"), ["Leche"]);
        assert_eq!(items("y"), ["y"]);
    }
}

//! What Talos keeps about its user across restarts: the preferences (name,
//! place, units; docs/spec/state.md), the user-correction table ("when I
//! say X, I mean Y"; ADR 0008), and the user's lists and notes (ADR 0020). One set per installation (DESIGN.md, non-
//! goals; docs/spec/decisions.md ruling 10).
//!
//! The engine holds the data in memory and hands every change to a
//! [`UserStore`]. Its home is the SQLite `user.db` (`knowledge::UserDb`,
//! with the `knowledge` feature; DESIGN.md section 7). Without that feature
//! the durable form is the small TOML file of v0.2 ([`FileStore`]), replaced
//! whole and atomically on each change, whose few fields map one to one
//! onto `user.db`'s tables; `UserDb` imports it once. [`MemoryStore`], the
//! engine's default, keeps nothing on disk: tests and golden files use it,
//! so they never read or write the user's home.

use std::collections::BTreeMap;
use std::fmt::{self, Write as _};
use std::fs;
use std::io::{self, Write as _};
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use serde::Deserialize;

use crate::normalise::normalise;
use crate::skill::{Preferences, Units};
use crate::{Error, IntentId};

/// Intents a taught phrase may never stand for: a short phrase must not be
/// able to delete anything, nor teach another phrase
/// (docs/spec/knowledge.md, teach.phrase). The engine ignores such an entry
/// and `teach.phrase` refuses to store one.
pub const NOT_TEACHABLE: &[&str] = &["preferences.forget", "teach.forget", "teach.phrase"];

/// One entry of the user-correction table: a message that **is** `phrase`
/// (after [`Correction::key`]) is handled as `intent` with `slots`, at the
/// rule stage and ahead of the patterns (ADR 0008).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Correction {
    /// The phrase, in its key form ([`Correction::key`]).
    pub phrase: String,
    /// What it means.
    pub intent: IntentId,
    /// Slot values, as text; each is read by its slot's extractor when the
    /// phrase is used, like a rule's capture.
    pub slots: BTreeMap<String, String>,
}

/// Characters a phrase key does not keep at either end: punctuation and
/// quotes ("Tira." is "tira").
const KEY_EDGES: &[char] = &[
    '.', ',', ';', ':', '!', '?', '¡', '¿', '"', '\'', '«', '»', '(', ')', '…',
];

impl Correction {
    /// A correction; the phrase is reduced to its key form.
    #[must_use]
    pub fn new(
        phrase: &str,
        intent: impl Into<String>,
        slots: BTreeMap<String, String>,
    ) -> Correction {
        Correction {
            phrase: Correction::key(phrase),
            intent: IntentId(intent.into()),
            slots,
        }
    }

    /// The form a message and a phrase are compared in: the match form
    /// (lower case, no accents, spaces collapsed), without punctuation or
    /// quotes at either end (docs/spec/knowledge.md, teach.phrase).
    #[must_use]
    pub fn key(text: &str) -> String {
        normalise(text)
            .folded
            .trim_matches(|c: char| c.is_whitespace() || KEY_EDGES.contains(&c))
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ")
    }
}

/// Everything kept about the user.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct UserData {
    /// Name, place and units.
    pub preferences: Preferences,
    /// The user-correction table, in the order the entries were made; a
    /// later entry for the same phrase replaces an earlier one.
    pub corrections: Vec<Correction>,
    /// The user's lists, in the order they were made; a list exists while
    /// it has items (docs/spec/state.md, lists).
    pub lists: Vec<List>,
    /// The user's notes, oldest first.
    pub notes: Vec<Note>,
    /// The euro reference rates last fetched (ADR 0021), if any.
    pub rates: Option<Rates>,
}

/// The euro foreign exchange reference rates of the European Central Bank
/// for one day, as fetched: a cache, not something the user said (ADR
/// 0021).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Rates {
    /// The day the rates are for, as the ECB dates them (`2026-12-11`).
    pub date: String,
    /// When they were last checked: the Unix second of the last fetch
    /// that succeeded, so that a day the ECB publishes nothing is fetched
    /// once, not on every question.
    pub checked_at: i64,
    /// Units of each currency for one euro, by ISO 4217 code, as the ECB
    /// writes them (`USD`, `1.0538`), in the order published.
    pub per_euro: Vec<(String, String)>,
}

impl Rates {
    /// Units of `code` for one euro, as written; `EUR` is 1.
    #[must_use]
    pub fn per_euro(&self, code: &str) -> Option<&str> {
        if code == "EUR" {
            return Some("1");
        }
        self.per_euro
            .iter()
            .find(|(c, _)| c == code)
            .map(|(_, r)| r.as_str())
    }
}

/// A list of the user's ("la lista de la compra"): its name as first
/// written, and its items in the order they were added.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct List {
    /// The name as the user first wrote it ("compra").
    pub name: String,
    /// When it was made (Unix seconds).
    pub created_at: i64,
    /// The items, oldest first.
    pub items: Vec<Item>,
}

/// One item of a list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Item {
    /// As the user wrote it ("Leche de avena").
    pub text: String,
    /// When it was added (Unix seconds).
    pub added_at: i64,
}

/// One note, kept verbatim.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Note {
    /// As the user wrote it.
    pub text: String,
    /// When it was taken (Unix seconds).
    pub added_at: i64,
}

/// The most lists kept.
pub const MAX_LISTS: usize = 50;
/// The most items of one list.
pub const MAX_ITEMS: usize = 200;
/// The longest item, list name or note's text over this many characters
/// is refused.
pub const MAX_ITEM_CHARS: usize = 120;
/// The most notes kept.
pub const MAX_NOTES: usize = 200;
/// The longest note, in characters.
pub const MAX_NOTE_CHARS: usize = 500;

/// A change to the user's lists or notes, asked for by a handler and
/// applied by the engine after it answered, at the turn's time. The handler
/// has checked it against the data as of the turn's start (the caps, what
/// is there); applying one that changes nothing writes nothing.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ListChange {
    /// Items added to a list, made if it does not exist; an item the list
    /// has (by [`List::key`]) is skipped.
    Add {
        /// The list's name.
        list: String,
        /// The items, as written.
        items: Vec<String>,
    },
    /// Items removed from a list (by key); a list left empty is removed.
    Remove {
        /// The list's name.
        list: String,
        /// The items, as written.
        items: Vec<String>,
    },
    /// A list emptied, and so removed.
    Clear {
        /// The list's name.
        list: String,
    },
    /// A note taken.
    Note(String),
    /// Notes removed, by their text.
    Unnote(Vec<String>),
}

impl List {
    /// The form names and items are compared in: [`Correction::key`]'s
    /// ("Leche." is "leche").
    #[must_use]
    pub fn key(text: &str) -> String {
        Correction::key(text)
    }

    /// The item with this key, if the list has it.
    #[must_use]
    pub fn item(&self, text: &str) -> Option<&Item> {
        let key = List::key(text);
        self.items.iter().find(|i| List::key(&i.text) == key)
    }
}

/// The version of the file format written by [`UserData::to_toml`].
const VERSION: u32 = 1;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawUser {
    version: u32,
    #[serde(default)]
    preferences: RawPreferences,
    #[serde(default)]
    correction: Vec<RawCorrection>,
    #[serde(default)]
    list: Vec<RawList>,
    #[serde(default)]
    note: Vec<RawNote>,
    rates: Option<RawRates>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawRates {
    date: String,
    checked_at: i64,
    #[serde(default)]
    rate: Vec<RawRate>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawRate {
    code: String,
    per_euro: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawList {
    name: String,
    created_at: i64,
    #[serde(default)]
    item: Vec<RawNote>,
}

/// A note, or a list's item: the same two fields.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawNote {
    text: String,
    added_at: i64,
}

#[derive(Deserialize, Default)]
#[serde(deny_unknown_fields)]
struct RawPreferences {
    name: Option<String>,
    place: Option<String>,
    units: Option<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawCorrection {
    phrase: String,
    intent: String,
    #[serde(default)]
    slots: BTreeMap<String, String>,
}

/// A TOML basic string.
fn quoted(text: &str) -> String {
    let mut out = String::with_capacity(text.len() + 2);
    out.push('"');
    for c in text.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\t' => out.push_str("\\t"),
            c if c.is_control() => {
                let _ = write!(out, "\\u{:04X}", u32::from(c));
            }
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

/// A TOML key: bare when it can be, quoted otherwise.
fn key(text: &str) -> String {
    if !text.is_empty()
        && text
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
    {
        text.to_owned()
    } else {
        quoted(text)
    }
}

impl UserData {
    /// Nothing kept.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.preferences.is_empty()
            && self.corrections.is_empty()
            && self.lists.is_empty()
            && self.notes.is_empty()
    }

    /// The list with this name ([`List::key`]), if there is one.
    #[must_use]
    pub fn list(&self, name: &str) -> Option<&List> {
        let key = List::key(name);
        self.lists.iter().find(|l| List::key(&l.name) == key)
    }

    /// Applies a change to the lists or notes at `now` (Unix seconds).
    /// Over a cap, or for an item or list that is not there, nothing
    /// happens: the handler said so already.
    pub fn apply_list(&mut self, change: &ListChange, now: i64) {
        match change {
            ListChange::Add { list, items } => {
                let key = List::key(list);
                let at = match self.lists.iter().position(|l| List::key(&l.name) == key) {
                    Some(at) => at,
                    None if self.lists.len() < MAX_LISTS && !key.is_empty() => {
                        self.lists.push(List {
                            name: list.trim().to_owned(),
                            created_at: now,
                            items: Vec::new(),
                        });
                        self.lists.len() - 1
                    }
                    None => return,
                };
                let target = &mut self.lists[at];
                for item in items {
                    let text = item.trim();
                    if target.items.len() < MAX_ITEMS
                        && !List::key(text).is_empty()
                        && text.chars().count() <= MAX_ITEM_CHARS
                        && target.item(text).is_none()
                    {
                        target.items.push(Item {
                            text: text.to_owned(),
                            added_at: now,
                        });
                    }
                }
                if target.items.is_empty() {
                    self.lists.remove(at);
                }
            }
            ListChange::Remove { list, items } => {
                let key = List::key(list);
                if let Some(at) = self.lists.iter().position(|l| List::key(&l.name) == key) {
                    let gone: Vec<String> = items.iter().map(|i| List::key(i)).collect();
                    self.lists[at]
                        .items
                        .retain(|i| !gone.contains(&List::key(&i.text)));
                    if self.lists[at].items.is_empty() {
                        self.lists.remove(at);
                    }
                }
            }
            ListChange::Clear { list } => {
                let key = List::key(list);
                self.lists.retain(|l| List::key(&l.name) != key);
            }
            ListChange::Note(text) => {
                let text = text.trim();
                if self.notes.len() < MAX_NOTES
                    && !text.is_empty()
                    && text.chars().count() <= MAX_NOTE_CHARS
                {
                    self.notes.push(Note {
                        text: text.to_owned(),
                        added_at: now,
                    });
                }
            }
            ListChange::Unnote(texts) => {
                for text in texts {
                    if let Some(at) = self.notes.iter().rposition(|n| &n.text == text) {
                        self.notes.remove(at);
                    }
                }
            }
        }
    }

    /// The correction for a message, if the message is one of the phrases.
    #[must_use]
    pub fn correction(&self, message: &str) -> Option<&Correction> {
        let key = Correction::key(message);
        if key.is_empty() {
            return None;
        }
        self.corrections.iter().rev().find(|c| c.phrase == key)
    }

    /// Adds a correction, replacing any for the same phrase.
    pub fn correct(&mut self, correction: Correction) {
        self.corrections.retain(|c| c.phrase != correction.phrase);
        self.corrections.push(correction);
    }

    /// Removes the correction for a phrase; whether there was one.
    pub fn uncorrect(&mut self, phrase: &str) -> bool {
        let key = Correction::key(phrase);
        let before = self.corrections.len();
        self.corrections.retain(|c| c.phrase != key);
        self.corrections.len() != before
    }

    /// The file form: TOML, every value a string, in a fixed order, so the
    /// same data is always the same bytes.
    #[must_use]
    pub fn to_toml(&self) -> String {
        let mut out = String::from(
            "# What Talos remembers about its user. Written by Talos; the whole\n\
             # file is replaced on every change.\n",
        );
        let _ = writeln!(out, "version = {VERSION}");
        let p = &self.preferences;
        if !p.is_empty() {
            out.push_str("\n[preferences]\n");
            if let Some(name) = p.name() {
                let _ = writeln!(out, "name = {}", quoted(name));
            }
            if let Some(place) = p.place() {
                let _ = writeln!(out, "place = {}", quoted(place));
            }
            if let Some(units) = p.units() {
                let _ = writeln!(out, "units = {}", quoted(units.as_str()));
            }
        }
        for c in &self.corrections {
            out.push_str("\n[[correction]]\n");
            let _ = writeln!(out, "phrase = {}", quoted(&c.phrase));
            let _ = writeln!(out, "intent = {}", quoted(c.intent.as_str()));
            if !c.slots.is_empty() {
                let slots: Vec<String> = c
                    .slots
                    .iter()
                    .map(|(k, v)| format!("{} = {}", key(k), quoted(v)))
                    .collect();
                let _ = writeln!(out, "slots = {{ {} }}", slots.join(", "));
            }
        }
        for list in &self.lists {
            out.push_str("\n[[list]]\n");
            let _ = writeln!(out, "name = {}", quoted(&list.name));
            let _ = writeln!(out, "created_at = {}", list.created_at);
            for item in &list.items {
                out.push_str("\n[[list.item]]\n");
                let _ = writeln!(out, "text = {}", quoted(&item.text));
                let _ = writeln!(out, "added_at = {}", item.added_at);
            }
        }
        for note in &self.notes {
            out.push_str("\n[[note]]\n");
            let _ = writeln!(out, "text = {}", quoted(&note.text));
            let _ = writeln!(out, "added_at = {}", note.added_at);
        }
        if let Some(rates) = &self.rates {
            out.push_str("\n[rates]\n");
            let _ = writeln!(out, "date = {}", quoted(&rates.date));
            let _ = writeln!(out, "checked_at = {}", rates.checked_at);
            for (code, rate) in &rates.per_euro {
                out.push_str("\n[[rates.rate]]\n");
                let _ = writeln!(out, "code = {}", quoted(code));
                let _ = writeln!(out, "per_euro = {}", quoted(rate));
            }
        }
        out
    }

    /// Reads the file form.
    ///
    /// # Errors
    ///
    /// [`Error::Store`] when the text is not TOML of this format, has
    /// another version, or names units that do not exist.
    pub fn from_toml(text: &str) -> Result<UserData, Error> {
        let raw: RawUser = toml::from_str(text).map_err(|e| Error::Store(e.to_string()))?;
        if raw.version != VERSION {
            return Err(Error::Store(format!(
                "version {} is not {VERSION}, the one this Talos reads",
                raw.version
            )));
        }
        let mut preferences = Preferences::NONE;
        if let Some(name) = raw.preferences.name {
            preferences = preferences.with_name(name);
        }
        if let Some(place) = raw.preferences.place {
            preferences = preferences.with_place(place);
        }
        if let Some(units) = raw.preferences.units {
            let units = Units::parse(&units)
                .ok_or_else(|| Error::Store(format!("unknown units `{units}`")))?;
            preferences = preferences.with_units(units);
        }
        let mut data = UserData {
            preferences,
            ..UserData::default()
        };
        for c in raw.correction {
            data.correct(Correction::new(&c.phrase, c.intent, c.slots));
        }
        data.lists = raw
            .list
            .into_iter()
            .map(|l| List {
                name: l.name,
                created_at: l.created_at,
                items: l
                    .item
                    .into_iter()
                    .map(|i| Item {
                        text: i.text,
                        added_at: i.added_at,
                    })
                    .collect(),
            })
            .collect();
        data.notes = raw
            .note
            .into_iter()
            .map(|n| Note {
                text: n.text,
                added_at: n.added_at,
            })
            .collect();
        data.rates = raw.rates.map(|r| Rates {
            date: r.date,
            checked_at: r.checked_at,
            per_euro: r.rate.into_iter().map(|x| (x.code, x.per_euro)).collect(),
        });
        Ok(data)
    }
}

/// Where the user's data is kept between runs.
pub trait UserStore: Send + Sync + fmt::Debug {
    /// What was kept, or nothing when nothing was.
    ///
    /// # Errors
    ///
    /// [`Error::Store`] when it exists but cannot be read.
    fn load(&self) -> Result<UserData, Error>;

    /// Keeps `data`, replacing what was kept.
    ///
    /// # Errors
    ///
    /// [`Error::Store`] when it cannot be written; what was kept before is
    /// then unchanged.
    fn save(&self, data: &UserData) -> Result<(), Error>;
}

/// A store in memory only: nothing survives the process, nothing touches
/// the disk. The engine's default, and what tests use.
#[derive(Debug, Default)]
pub struct MemoryStore {
    data: Mutex<UserData>,
}

impl MemoryStore {
    /// A store holding `data` to begin with.
    #[must_use]
    pub fn new(data: UserData) -> Self {
        Self {
            data: Mutex::new(data),
        }
    }

    /// What was saved last.
    #[must_use]
    pub fn saved(&self) -> UserData {
        self.data
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .clone()
    }
}

impl UserStore for MemoryStore {
    fn load(&self) -> Result<UserData, Error> {
        Ok(self.saved())
    }

    fn save(&self, data: &UserData) -> Result<(), Error> {
        data.clone_into(
            &mut self
                .data
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner),
        );
        Ok(())
    }
}

/// A store in one TOML file ([`UserData::to_toml`]). A missing file is no
/// data. Saving writes a sibling temporary file, flushes it to disk and
/// renames it over the old one, so a crash leaves the old file or the new
/// one, never half of either.
#[derive(Debug, Clone)]
pub struct FileStore {
    path: PathBuf,
}

/// The file's name inside the data directory.
pub const FILE_NAME: &str = "user.toml";

impl FileStore {
    /// A store at `path`; nothing is read until [`UserStore::load`].
    #[must_use]
    pub fn new(path: impl Into<PathBuf>) -> Self {
        Self { path: path.into() }
    }

    /// A store at [`FILE_NAME`] inside a data directory.
    #[must_use]
    pub fn in_dir(dir: &Path) -> Self {
        Self::new(dir.join(FILE_NAME))
    }

    /// Where it is.
    #[must_use]
    pub fn path(&self) -> &Path {
        &self.path
    }

    fn error(&self, e: &io::Error) -> Error {
        Error::Store(format!("{}: {e}", self.path.display()))
    }
}

impl UserStore for FileStore {
    fn load(&self) -> Result<UserData, Error> {
        match fs::read_to_string(&self.path) {
            Ok(text) => UserData::from_toml(&text)
                .map_err(|e| Error::Store(format!("{}: {e}", self.path.display()))),
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(UserData::default()),
            Err(e) => Err(self.error(&e)),
        }
    }

    fn save(&self, data: &UserData) -> Result<(), Error> {
        if let Some(dir) = self.path.parent().filter(|d| !d.as_os_str().is_empty()) {
            fs::create_dir_all(dir).map_err(|e| self.error(&e))?;
        }
        let mut temporary = self.path.clone().into_os_string();
        temporary.push(".tmp");
        let temporary = PathBuf::from(temporary);
        let write = || -> io::Result<()> {
            let mut file = fs::File::create(&temporary)?;
            file.write_all(data.to_toml().as_bytes())?;
            file.sync_all()?;
            fs::rename(&temporary, &self.path)
        };
        write().map_err(|e| {
            let _ = fs::remove_file(&temporary);
            self.error(&e)
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> UserData {
        let mut data = UserData {
            preferences: Preferences::NONE
                .with_name("Dr. \"Sam\" O'Neil")
                .with_place("Nueva York")
                .with_units(Units::Imperial),
            ..UserData::default()
        };
        data.apply_list(
            &ListChange::Add {
                list: "Compra".to_owned(),
                items: vec!["leche".to_owned(), "pan \"bueno\"".to_owned()],
            },
            1_800_000_000,
        );
        data.apply_list(
            &ListChange::Note("llamar a Eva\nmañana".to_owned()),
            1_800_000_100,
        );
        data.correct(Correction::new("¡Tira!", "random.dice", BTreeMap::new()));
        data.correct(Correction::new(
            "la de Tokio",
            "timezones.time_in",
            BTreeMap::from([("place".to_owned(), "Tokio".to_owned())]),
        ));
        data.rates = Some(Rates {
            date: "2026-12-11".to_owned(),
            checked_at: 1_800_000_200,
            per_euro: vec![("USD".to_owned(), "1.0538".to_owned())],
        });
        data
    }

    #[test]
    fn list_changes_keep_the_caps_and_skip_duplicates() {
        let mut data = UserData::default();
        let add = |list: &str, items: &[&str]| ListChange::Add {
            list: list.to_owned(),
            items: items.iter().map(|i| (*i).to_owned()).collect(),
        };
        data.apply_list(&add("Compra", &["Leche", "leche.", "pan"]), 1);
        assert_eq!(
            data.list("compra").unwrap().items.len(),
            2,
            "a duplicate is skipped"
        );
        let many: Vec<String> = (0..MAX_ITEMS + 5).map(|i| format!("cosa {i}")).collect();
        let many: Vec<&str> = many.iter().map(String::as_str).collect();
        data.apply_list(&add("compra", &many), 2);
        assert_eq!(data.list("COMPRA").unwrap().items.len(), MAX_ITEMS);
        let long = "x".repeat(MAX_ITEM_CHARS + 1);
        data.apply_list(&add("otra", &[&long]), 3);
        assert!(
            data.list("otra").is_none(),
            "nothing kept, no empty list made"
        );
        data.apply_list(
            &ListChange::Remove {
                list: "compra".to_owned(),
                items: vec!["LECHE".to_owned()],
            },
            4,
        );
        assert!(data.list("compra").unwrap().item("leche").is_none());
        data.apply_list(
            &ListChange::Clear {
                list: "Compra".to_owned(),
            },
            5,
        );
        assert!(data.lists.is_empty(), "an emptied list is gone");
        for i in 0..=MAX_LISTS {
            data.apply_list(&add(&format!("lista {i}"), &["x"]), 6);
        }
        assert_eq!(data.lists.len(), MAX_LISTS);
    }

    #[test]
    fn the_file_form_round_trips_byte_for_byte() {
        let data = sample();
        let text = data.to_toml();
        assert!(text.contains("phrase = \"tira\""), "{text}");
        let back = UserData::from_toml(&text).unwrap();
        assert_eq!(back, data);
        assert_eq!(back.to_toml(), text);
        assert_eq!(
            UserData::from_toml("version = 1\n").unwrap(),
            UserData::default()
        );
        assert!(UserData::from_toml("version = 2\n").is_err());
        assert!(UserData::from_toml("version = 1\n[preferences]\nunits = \"cubits\"\n").is_err());
        assert!(UserData::from_toml("version = 1\ncolour = \"red\"\n").is_err());
    }

    #[test]
    fn phrases_match_the_whole_message_after_normalisation() {
        let data = sample();
        assert_eq!(
            data.correction("Tira.").map(|c| c.intent.as_str()),
            Some("random.dice")
        );
        assert!(data.correction("  TIRA  ").is_some());
        assert!(data.correction("tira dos veces").is_none());
        assert!(data.correction("La de Tokió?").is_some());
        assert!(data.correction("?").is_none());
        let mut data = data;
        data.correct(Correction::new("tira", "random.coin", BTreeMap::new()));
        assert_eq!(data.corrections.len(), 2);
        assert_eq!(
            data.correction("tira").map(|c| c.intent.as_str()),
            Some("random.coin")
        );
        assert!(data.uncorrect("TIRA"));
        assert!(!data.uncorrect("tira"));
    }

    #[test]
    fn a_file_store_writes_whole_files_and_reads_them_back() {
        let dir = std::env::temp_dir().join(format!("talos-user-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let store = FileStore::in_dir(&dir.join("nested"));
        assert_eq!(store.load().unwrap(), UserData::default());
        store.save(&sample()).unwrap();
        assert_eq!(store.load().unwrap(), sample());
        store.save(&UserData::default()).unwrap();
        assert_eq!(store.load().unwrap(), UserData::default());
        let entries: Vec<_> = fs::read_dir(dir.join("nested")).unwrap().collect();
        assert_eq!(entries.len(), 1, "no temporary file is left behind");
        fs::write(store.path(), "not toml [").unwrap();
        assert!(store.load().is_err());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_memory_store_keeps_the_last_save() {
        let store = MemoryStore::new(sample());
        assert_eq!(store.load().unwrap(), sample());
        store.save(&UserData::default()).unwrap();
        assert!(store.saved().is_empty());
    }
}

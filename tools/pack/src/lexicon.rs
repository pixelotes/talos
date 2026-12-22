//! `talos-pack lexicon`: the word-pair lexicon pack (docs/KNOWLEDGE.md,
//! "The word-pair lexicon") from `WikDict`'s SQLite databases.
//!
//! `WikDict` (<https://www.wikdict.com>) turns Wiktionary, through `DBnary`, into
//! bilingual dictionaries under CC BY-SA. Its SQLite export holds, per
//! direction, a `simple_translation` table: `written_rep` (the headword),
//! `trans_list` (candidate translations, best first, separated by " | ")
//! and `max_score` (how well attested the entry is). This builder reads
//! `es-en.sqlite3` and `en-es.sqlite3` from one directory and writes a pack
//! whose only rows are `word_pair`: no concepts, no senses, nothing merged
//! into the concept store. `translate` reads it last, as a fallback, and
//! says so.
//!
//! Cleaning is deterministic and conservative: markup, empty and over-long
//! entries are dropped, duplicates are folded by match form, and each word
//! keeps at most [`MAX_CANDIDATES`] candidates in the source's order. No
//! translation is invented or reworded. The same files always give the
//! same bytes.

use std::collections::{BTreeMap, HashSet};
use std::path::Path;

use rusqlite::{Connection, OpenFlags, params};
use sha2::{Digest, Sha256};
use talos_core::knowledge::key;
use talos_core::knowledge::schema::{self, DbKind};

/// Candidates kept per word, best first.
const MAX_CANDIDATES: usize = 5;
/// Longer than this is a gloss or a sentence, not a translation.
const MAX_CHARS: usize = 60;
/// More words than this is a phrase Talos will not be asked to translate
/// as a word.
const MAX_WORDS: usize = 4;

const LICENSE: &str = "CC-BY-SA-3.0";
const URL: &str = "https://www.wikdict.com/page/download";

/// What was read and written, for the person building.
#[derive(Debug, Default)]
pub(crate) struct Report {
    lines: Vec<String>,
}

impl Report {
    fn count(&mut self, what: &str, n: usize) {
        self.lines.push(format!("{n:>9}  {what}"));
    }

    pub(crate) fn text(&self) -> String {
        let mut text = self.lines.join("\n");
        text.push('\n');
        text
    }
}

fn sql(e: &rusqlite::Error) -> String {
    e.to_string()
}

fn hex(bytes: &[u8]) -> String {
    use std::fmt::Write as _;
    bytes.iter().fold(String::new(), |mut s, b| {
        let _ = write!(s, "{b:02x}");
        s
    })
}

/// A headword or candidate as stored, or `None` when it is markup, empty,
/// or too long to be a word or short phrase. Surrounding quotes the source
/// adds around some entries are stripped; nothing else is reworded.
fn clean(raw: &str) -> Option<String> {
    let text = raw.trim().trim_matches('"').trim();
    if text.is_empty()
        || text.chars().count() > MAX_CHARS
        || text.split_whitespace().count() > MAX_WORDS
        || text.contains(['[', ']', '<', '>', '{', '}', '|', '\n'])
        || text.contains("://")
    {
        return None;
    }
    Some(text.split_whitespace().collect::<Vec<_>>().join(" "))
}

/// One direction as read: match form → (headword as written, candidates in
/// order). Rows arrive best-attested first, so the first spelling and the
/// first candidates win.
#[derive(Debug, Default)]
struct Direction {
    words: BTreeMap<String, (String, Vec<String>)>,
    rows: usize,
    dropped: usize,
}

fn read_direction(path: &Path) -> Result<Direction, String> {
    let conn = Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_ONLY)
        .map_err(|e| format!("{}: {e}", path.display()))?;
    let mut statement = conn
        .prepare(
            "SELECT written_rep, trans_list FROM simple_translation \
             ORDER BY max_score DESC, written_rep, trans_list",
        )
        .map_err(|e| format!("{}: {e} (is it a WikDict SQLite file?)", path.display()))?;
    let rows = statement
        .query_map([], |row| {
            Ok((
                row.get::<_, Option<String>>(0)?,
                row.get::<_, Option<String>>(1)?,
            ))
        })
        .map_err(|e| sql(&e))?;
    let mut direction = Direction::default();
    for row in rows {
        let (written, trans) = row.map_err(|e| sql(&e))?;
        direction.rows += 1;
        let (Some(word), Some(trans)) = (written.as_deref().and_then(clean), trans) else {
            direction.dropped += 1;
            continue;
        };
        let form = key(&word);
        if form.is_empty() {
            direction.dropped += 1;
            continue;
        }
        let entry = direction
            .words
            .entry(form.clone())
            .or_insert_with(|| (word, Vec::new()));
        let mut seen: HashSet<String> = entry.1.iter().map(|t| key(t)).collect();
        for candidate in trans.split('|') {
            if entry.1.len() >= MAX_CANDIDATES {
                break;
            }
            let Some(target) = clean(candidate) else {
                direction.dropped += 1;
                continue;
            };
            let target_form = key(&target);
            if target_form.is_empty() || target_form == form || !seen.insert(target_form) {
                continue;
            }
            entry.1.push(target);
        }
    }
    direction
        .words
        .retain(|_, (_, targets)| !targets.is_empty());
    Ok(direction)
}

/// Builds the lexicon pack `out` from `es-en.sqlite3` and `en-es.sqlite3`
/// in `dir`.
///
/// # Errors
///
/// A message for a person when a file is missing, is not a `WikDict` SQLite
/// database, or a statement fails.
pub(crate) fn build(dir: &Path, out: &Path) -> Result<Report, String> {
    let mut report = Report::default();
    let mut directions = Vec::new();
    let mut source_files = Vec::new();
    for (lang, file) in [("es", "es-en.sqlite3"), ("en", "en-es.sqlite3")] {
        let path = dir.join(file);
        let bytes = std::fs::read(&path).map_err(|e| format!("{}: {e}", path.display()))?;
        let sum = hex(&Sha256::digest(&bytes));
        report.lines.push(format!("source: {file} {sum}"));
        source_files.push(format!("{file} {sum}"));
        directions.push((lang, read_direction(&path)?));
    }
    // The download directory names its snapshot (2_2026-11); anything else
    // is versioned by content.
    let version = dir
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .filter(|n| n.chars().any(|c| c.is_ascii_digit()))
        .unwrap_or_else(|| hex(&Sha256::digest(source_files.join(" ")))[..12].to_owned());

    let notice = format!(
        "Word pairs from WikDict ({URL}), which derives them from Wiktionary \
         through DBnary, licence {LICENSE}. Converted without rewording from \
         es-en.sqlite3 and en-es.sqlite3; markup and over-long entries were \
         dropped, duplicates folded, and each word keeps at most \
         {MAX_CANDIDATES} candidates. A word-pair lexicon, not concepts: \
         Talos uses it only as a translation fallback and says so."
    );
    let mut conn = Connection::open_in_memory().map_err(|e| sql(&e))?;
    let tx = conn.transaction().map_err(|e| sql(&e))?;
    schema::migrate(&tx, "main", DbKind::Pack).map_err(|e| e.to_string())?;
    for (k, v) in [
        ("id", "lexicon"),
        ("version", version.as_str()),
        ("title", "WikDict word-pair lexicon (es-en, en-es)"),
        ("languages", "es en"),
        ("license", LICENSE),
        ("notice", notice.as_str()),
        ("source_files", &source_files.join("; ")),
    ] {
        tx.execute(
            "INSERT OR REPLACE INTO meta (key, value) VALUES (?1, ?2)",
            [k, v],
        )
        .map_err(|e| sql(&e))?;
    }
    tx.execute(
        "INSERT INTO source (id, kind, name, license, url, added_at) \
         VALUES (1, 'import', 'WikDict', ?1, ?2, 0)",
        params![LICENSE, URL],
    )
    .map_err(|e| sql(&e))?;
    {
        let mut pair = tx
            .prepare(
                "INSERT INTO word_pair (lang, word, form, target, rank, source_id) \
                 VALUES (?1, ?2, ?3, ?4, ?5, 1)",
            )
            .map_err(|e| sql(&e))?;
        for (lang, direction) in &directions {
            let mut pairs = 0_usize;
            for (form, (word, targets)) in &direction.words {
                for (rank, target) in targets.iter().enumerate() {
                    let rank = i64::try_from(rank).unwrap_or(i64::MAX);
                    pair.execute(params![lang, word, form, target, rank])
                        .map_err(|e| sql(&e))?;
                    pairs += 1;
                }
            }
            report.count(&format!("{lang} rows read"), direction.rows);
            report.count(&format!("{lang} words kept"), direction.words.len());
            report.count(&format!("{lang} word pairs"), pairs);
            report.count(
                &format!("{lang} entries dropped (markup, empty, over-long)"),
                direction.dropped,
            );
        }
    }
    tx.commit().map_err(|e| sql(&e))?;
    conn.execute_batch("ANALYZE").map_err(|e| sql(&e))?;
    if let Some(parent) = out.parent().filter(|d| !d.as_os_str().is_empty()) {
        std::fs::create_dir_all(parent).map_err(|e| format!("{}: {e}", parent.display()))?;
    }
    match std::fs::remove_file(out) {
        Ok(()) => {}
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
        Err(e) => return Err(format!("{}: {e}", out.display())),
    }
    let path = out.to_str().ok_or("not a UTF-8 path")?;
    conn.execute("VACUUM INTO ?1", [path])
        .map_err(|e| format!("{}: {e}", out.display()))?;
    let notice_path = out.with_extension("NOTICE");
    std::fs::write(&notice_path, format!("{notice}\n"))
        .map_err(|e| format!("{}: {e}", notice_path.display()))?;
    Ok(report)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixture(dir: &Path, file: &str, rows: &[(&str, &str, f64)]) {
        let conn = Connection::open(dir.join(file)).unwrap();
        conn.execute_batch(
            "CREATE TABLE simple_translation(written_rep TEXT, trans_list, max_score, rel_importance)",
        )
        .unwrap();
        for (word, trans, score) in rows {
            conn.execute(
                "INSERT INTO simple_translation VALUES (?1, ?2, ?3, NULL)",
                params![word, trans, score],
            )
            .unwrap();
        }
    }

    #[test]
    fn cleaning_drops_markup_and_glosses() {
        assert_eq!(clean("  guitarra "), Some("guitarra".to_owned()));
        assert_eq!(clean("\"banco\""), Some("banco".to_owned()));
        assert_eq!(clean("[[cuantos más, mejor]]"), None);
        assert_eq!(clean("<b>dog</b>"), None);
        assert_eq!(clean(""), None);
        assert_eq!(clean("one two three four five"), None);
        assert_eq!(clean(&"x".repeat(61)), None);
    }

    #[test]
    fn wikdict_files_become_a_lexicon_pack_translate_can_ask() {
        use talos_core::Lang;
        use talos_core::knowledge::Knowledge;

        let dir = std::env::temp_dir().join(format!("talos-lexicon-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        fixture(
            &dir,
            "es-en.sqlite3",
            &[
                ("banco", "bench | bank | banco", 132.5),
                ("Banco", "bank | bench", 10.0),
                ("guitarra", "guitar", 231.0),
                ("\"[[ruido]]\"", "noise", 12.0),
                ("perro", "dog | dog | [[can]]", 165.6),
            ],
        );
        fixture(
            &dir,
            "en-es.sqlite3",
            &[
                (
                    "dog",
                    "perro | can | perseguir | pichicho | tuso | vaca",
                    201.0,
                ),
                ("guitar", "guitarra | jarana", 240.0),
            ],
        );
        let out = dir.join("lexicon.talospack");
        build(&dir, &out).unwrap();
        let first = std::fs::read(&out).unwrap();
        build(&dir, &out).unwrap();
        assert_eq!(
            first,
            std::fs::read(&out).unwrap(),
            "the same files give the same bytes"
        );

        let checked = talos_core::knowledge::pack::check(&out).unwrap();
        assert_eq!(checked.problems, Vec::<String>::new());
        assert_eq!(checked.info.id, "lexicon");
        assert_eq!(checked.info.license, LICENSE);
        let mut k = Knowledge::empty().unwrap();
        assert!(k.attach(&out), "{:?}", k.refused());

        let banco = k.word_pairs("banco", Lang::Es).unwrap().unwrap();
        assert_eq!(banco.translations, ["bench", "bank"]);
        assert_eq!(banco.source.name, "WikDict");
        let dog = k.word_pairs("dog", Lang::En).unwrap().unwrap();
        assert_eq!(dog.translations.len(), MAX_CANDIDATES);
        assert_eq!(dog.translations[0], "perro");
        assert!(k.word_pairs("ruido", Lang::Es).unwrap().is_none());
        // Pairs are not concepts: the concept queries do not see them.
        assert!(k.lookup("guitarra", Lang::Es).unwrap().is_none());
        std::fs::remove_dir_all(&dir).unwrap();
    }
}

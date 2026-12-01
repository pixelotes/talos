//! The works entities pack (ADR 0019, first cut): films with their
//! directors and literary works with their authors, from the Wikidata
//! snapshot that `knowledge/sources/export-works.py` writes.
//!
//! The three files are read strictly (a line that is not a row is an error
//! naming the file and line: a truncated export is never data), turned into
//! a pack source and built by `build_file`, so the pack passes every check
//! a hand-written source does and the same snapshot gives the same bytes.
//!
//! - A work is a concept `wd:Q…` of kind `entity`, `instance_of` its class
//!   (`wd:Q11424` film, `wd:Q7725634` literary work), with its year as a
//!   `published` literal and its director or authors as `directed_by` /
//!   `written_by` claims.
//! - A person a work points at is a concept with names only.
//! - Names are `name` (the label) and `alias` lexemes. A title with a
//!   subtitle also gets the part before it as an alias ("Alien" for
//!   "Alien, el octavo pasajero"). A sense's rank is the work's place in
//!   the popularity order (sitelinks, most first), so a shared name reads
//!   as the most popular work; people rank after every work.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use std::path::Path;

use talos_core::knowledge::build::build_file;
use talos_core::knowledge::key;

/// Where a person ranks among names: after every work.
const PERSON_RANK: usize = 1_000_000;

/// What a build did, for the report.
pub(crate) struct Report {
    pub(crate) lines: Vec<String>,
}

struct Work {
    kind: String,
    sitelinks: u32,
    year: Option<String>,
}

fn rows<'a>(text: &'a str, file: &str, columns: usize) -> Result<Vec<Vec<&'a str>>, String> {
    let mut out = Vec::new();
    for (n, line) in text.lines().enumerate() {
        if line.starts_with("# ") || line.is_empty() {
            continue;
        }
        let fields: Vec<&str> = line.split('\t').collect();
        let item_ok = fields.first().is_some_and(|f| is_item(f));
        if fields.len() != columns || !item_ok {
            return Err(format!("{file}:{}: not a row of {columns} columns", n + 1));
        }
        out.push(fields);
    }
    Ok(out)
}

fn is_item(text: &str) -> bool {
    text.strip_prefix('Q')
        .is_some_and(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()))
}

/// The snapshot date from the files' first comment line.
fn snapshot_date(text: &str) -> Option<String> {
    let line = text.lines().next()?;
    let date = line.rsplit(' ').next()?;
    (date.len() == 10 && date.as_bytes()[4] == b'-').then(|| date.to_owned())
}

/// A TOML basic string.
fn quoted(text: &str) -> String {
    let mut out = String::with_capacity(text.len() + 2);
    out.push('"');
    for c in text.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            c if c.is_control() => {
                let _ = write!(out, "\\u{:04X}", u32::from(c));
            }
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

/// The part of a title before its subtitle, when there is one worth a name.
fn short_title(title: &str) -> Option<&str> {
    let cut = [": ", ", ", " - ", " – "]
        .iter()
        .filter_map(|sep| title.find(sep))
        .min()?;
    let short = title[..cut].trim();
    (key(short).chars().count() >= 3).then_some(short)
}

/// Names by item, then language: (part of speech, text).
type Names<'a> = BTreeMap<&'a str, BTreeMap<&'a str, Vec<(&'a str, String)>>>;

/// The three files of a snapshot, read.
struct Snapshot<'a> {
    date: String,
    works: BTreeMap<&'a str, Work>,
    names: Names<'a>,
    claims: Vec<(&'a str, &'a str, &'a str)>,
}

fn read_snapshot<'a>(
    works_text: &'a str,
    names_text: &'a str,
    claims_text: &'a str,
) -> Result<Snapshot<'a>, String> {
    let date = snapshot_date(works_text).ok_or("works.tsv: no snapshot date on its first line")?;
    let mut works = BTreeMap::new();
    for f in rows(works_text, "works.tsv", 4)? {
        let kind = match f[1] {
            "film" | "book" => f[1].to_owned(),
            other => return Err(format!("works.tsv: unknown kind `{other}`")),
        };
        let sitelinks = f[2]
            .parse()
            .map_err(|_| format!("works.tsv: bad sitelinks `{}`", f[2]))?;
        let year = (!f[3].is_empty()).then(|| f[3].to_owned());
        works.insert(
            f[0],
            Work {
                kind,
                sitelinks,
                year,
            },
        );
    }
    let mut names: Names<'a> = BTreeMap::new();
    for f in rows(names_text, "names.tsv", 4)? {
        let pos = match f[2] {
            "label" => "name",
            "alias" => "alias",
            other => return Err(format!("names.tsv: unknown role `{other}`")),
        };
        if !matches!(f[1], "es" | "en") {
            return Err(format!("names.tsv: unknown language `{}`", f[1]));
        }
        names
            .entry(f[0])
            .or_default()
            .entry(f[1])
            .or_default()
            .push((pos, f[3].to_owned()));
    }
    let mut claims = Vec::new();
    for f in rows(claims_text, "claims.tsv", 3)? {
        if !matches!(f[1], "directed_by" | "written_by") || !is_item(f[2]) {
            return Err(format!("claims.tsv: bad claim `{}`", f.join(" ")));
        }
        claims.push((f[0], f[1], f[2]));
    }
    Ok(Snapshot {
        date,
        works,
        names,
        claims,
    })
}

/// The pack's head: manifest, source, predicates, the two classes.
fn head(date: &str) -> String {
    let mut source = String::new();
    let _ = write!(
        source,
        "[pack]\nid = \"works\"\nversion = {quoted}\ntitle = \"Films and books (Wikidata)\"\n\
         languages = [\"es\", \"en\"]\nlicense = \"CC0-1.0\"\n\
         notice = \"Films, literary works, their directors and authors from Wikidata \
         (https://www.wikidata.org), CC0 1.0; snapshot of {date}.\"\n\
         date = {quoted}\nsource = \"wikidata\"\nrole = \"entities\"\n\n\
         [[source]]\nname = \"wikidata\"\nkind = \"pack\"\nlicense = \"CC0-1.0\"\n\
         url = \"https://www.wikidata.org\"\n\n",
        quoted = quoted(date),
    );
    for (name, inverse) in [
        ("instance_of", None),
        ("directed_by", Some("directed")),
        ("written_by", Some("wrote")),
        ("published", None),
    ] {
        let _ = write!(source, "[[predicate]]\nname = {}\n", quoted(name));
        if let Some(inverse) = inverse {
            let _ = writeln!(source, "inverse = {}", quoted(inverse));
        }
        source.push('\n');
    }
    for (id, es, en) in [
        ("wd:Q11424", "película", "film"),
        ("wd:Q7725634", "obra literaria", "literary work"),
    ] {
        let _ = write!(
            source,
            "[[concept]]\nid = {}\nkind = \"class\"\nes = [{{ lemma = {}, pos = \"name\" }}]\n\
             en = [{{ lemma = {}, pos = \"name\" }}]\n\n",
            quoted(id),
            quoted(es),
            quoted(en)
        );
    }
    source
}

/// One concept's lexeme lists, Spanish then English: names before other
/// names, then the short titles of a work; one per spelling.
fn lexemes(
    by_lang: &BTreeMap<&str, Vec<(&str, String)>>,
    rank: usize,
    work: bool,
) -> [Vec<String>; 2] {
    ["es", "en"].map(|lang| {
        let mut seen: BTreeSet<String> = BTreeSet::new();
        let mut entries: Vec<(&str, String)> = by_lang.get(lang).cloned().unwrap_or_default();
        entries.sort_by_key(|(pos, _)| *pos != "name");
        let shorts: Vec<String> = entries
            .iter()
            .filter(|_| work)
            .filter_map(|(_, t)| short_title(t).map(str::to_owned))
            .collect();
        entries.extend(shorts.into_iter().map(|t| ("alias", t)));
        entries
            .into_iter()
            .filter(|(_, text)| !key(text).is_empty() && seen.insert(text.to_lowercase()))
            .map(|(pos, text)| {
                format!(
                    "{{ lemma = {}, pos = \"{pos}\", rank = {rank} }}",
                    quoted(&text)
                )
            })
            .collect()
    })
}

/// The notice beside the pack, as its licence and sources ask.
fn write_notice(out: &Path, date: &str) -> Result<(), String> {
    let path = out.with_extension("NOTICE");
    std::fs::write(
        &path,
        format!(
            "Films, literary works, their directors and authors from Wikidata \
             (https://www.wikidata.org), CC0 1.0; snapshot of {date}.\n"
        ),
    )
    .map_err(|e| format!("{}: {e}", path.display()))
}

/// Builds the pack from the snapshot in `dir` into `out`.
pub(crate) fn build(dir: &Path, out: &Path) -> Result<Report, String> {
    let read = |name: &str| {
        std::fs::read_to_string(dir.join(name))
            .map_err(|e| format!("{}: {e}", dir.join(name).display()))
    };
    let (works_text, names_text, claims_text) =
        (read("works.tsv")?, read("names.tsv")?, read("claims.tsv")?);
    let snap = read_snapshot(&works_text, &names_text, &claims_text)?;

    // Popularity order: sitelinks, most first, then item number.
    let mut order: Vec<&str> = snap.works.keys().copied().collect();
    order.sort_by_key(|q| {
        (
            std::cmp::Reverse(snap.works[q].sitelinks),
            q[1..].parse::<u64>().unwrap_or(0),
        )
    });
    let rank: BTreeMap<&str, usize> = order.iter().enumerate().map(|(i, q)| (*q, i)).collect();

    // A concept for every work and every person with a usable name.
    let mut source = head(&snap.date);
    let mut written: BTreeSet<&str> = BTreeSet::new();
    let mut nameless = 0;
    let people: BTreeSet<&str> = snap.claims.iter().map(|c| c.2).collect();
    let concepts = order.iter().copied().chain(
        people
            .iter()
            .copied()
            .filter(|p| !snap.works.contains_key(p)),
    );
    for item in concepts {
        let r = rank.get(item).copied().unwrap_or(PERSON_RANK);
        let lists = snap.names.get(item).map_or_else(Default::default, |n| {
            lexemes(n, r, snap.works.contains_key(item))
        });
        if lists.iter().all(Vec::is_empty) {
            nameless += 1;
            continue;
        }
        written.insert(item);
        let _ = write!(
            source,
            "[[concept]]\nid = \"wd:{item}\"\nkind = \"entity\"\n"
        );
        for (lang, list) in ["es", "en"].iter().zip(&lists) {
            if !list.is_empty() {
                let _ = writeln!(source, "{lang} = [{}]", list.join(", "));
            }
        }
        source.push('\n');
    }

    // Claims between written concepts only.
    let mut lines: Vec<String> = Vec::new();
    let mut claim = |s: &str, p: &str, value: String| {
        let id = lines.len() + 1;
        lines.push(format!(
            "  {{ id = {id}, s = \"wd:{s}\", p = \"{p}\", {value} }},"
        ));
    };
    for item in order.iter().filter(|i| written.contains(*i)) {
        let work = &snap.works[item];
        let class = if work.kind == "film" {
            "wd:Q11424"
        } else {
            "wd:Q7725634"
        };
        claim(item, "instance_of", format!("o = \"{class}\""));
        if let Some(year) = &work.year {
            claim(item, "published", format!("literal = {}", quoted(year)));
        }
    }
    let mut dropped_claims = 0;
    for (s, p, o) in &snap.claims {
        if written.contains(s) && written.contains(o) {
            claim(s, p, format!("o = \"wd:{o}\""));
        } else {
            dropped_claims += 1;
        }
    }
    source.push_str("[relations]\nclaims = [\n");
    source.push_str(&lines.join("\n"));
    source.push_str("\n]\n");

    build_file(&source, out).map_err(|e| e.to_string())?;
    write_notice(out, &snap.date)?;
    let films = snap.works.values().filter(|w| w.kind == "film").count();
    Ok(Report {
        lines: vec![
            format!(
                "snapshot {}: {} works ({films} films, {} books), {} claims",
                snap.date,
                snap.works.len(),
                snap.works.len() - films,
                snap.claims.len()
            ),
            format!("concepts written: {} (works and people)", written.len()),
            format!("DROPPED items with no Spanish or English name: {nameless}"),
            format!("DROPPED claims to or from an item left out: {dropped_claims}"),
        ],
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn short_titles_and_strict_rows() {
        assert_eq!(short_title("Alien, el octavo pasajero"), Some("Alien"));
        assert_eq!(
            short_title("Star Wars: Episode IV – A New Hope"),
            Some("Star Wars")
        );
        assert_eq!(short_title("Interstellar"), None);
        assert_eq!(
            short_title("It: Capítulo 2"),
            None,
            "too short to be a name"
        );
        assert!(rows("# c\nQ1\tfilm\t3\t2000\n", "w", 4).is_ok());
        assert!(rows("Q1\tfilm\t3\n", "w", 4).is_err());
        assert!(rows("x1\tfilm\t3\t2000\n", "w", 4).is_err());
        assert_eq!(quoted("a \"b\" \\ c"), r#""a \"b\" \\ c""#);
    }
}

//! The entities pack (ADR 0019): works, places, people, chemical elements,
//! languages, rivers and islands, from the Wikidata snapshot that
//! `knowledge/sources/export-entities.py` writes.
//!
//! The four files are read strictly (a line that is not a row is an error
//! naming the file and line: a truncated export is never data), turned into
//! a pack source and built by `build_file`, so the pack passes every check
//! a hand-written source does and the same snapshot gives the same bytes.
//!
//! - A selected item is a concept `wd:Q…` of kind `entity`, `instance_of`
//!   each class of the kinds it was selected as (Australia: country and
//!   city), with its claims to other items (`capital`, `directed_by`…) and
//!   its literals (`population`, `born_on`, `symbol`…; quantities in SI
//!   units).
//! - An item a claim points at but not selected (a small town, a sea, an
//!   occupation) is a concept with names only.
//! - Names are `name` (the label) and `alias` lexemes. A work's title with a
//!   subtitle also gets the part before it as an alias ("Alien" for
//!   "Alien, el octavo pasajero"). A sense's rank is the item's place in
//!   the popularity order (sitelinks, most first), so a shared name reads
//!   as the most popular thing; names-only items rank after every selected
//!   one.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use std::path::Path;

use talos_core::knowledge::build::build_file;
use talos_core::knowledge::key;

/// Where a names-only item ranks: after every selected one.
const NAMES_ONLY_RANK: usize = 10_000_000;

/// The kinds of the snapshot: (kind, class concept, Spanish, English).
const KINDS: &[(&str, &str, &str, &str)] = &[
    ("film", "wd:Q11424", "película", "film"),
    ("book", "wd:Q7725634", "obra literaria", "literary work"),
    (
        "country",
        "wd:Q3624078",
        "estado soberano",
        "sovereign state",
    ),
    ("city", "wd:Q515", "ciudad", "city"),
    ("person", "wd:Q5", "ser humano", "human"),
    (
        "element",
        "wd:Q11344",
        "elemento químico",
        "chemical element",
    ),
    ("language", "wd:Q34770", "lengua", "language"),
    ("river", "wd:Q4022", "río", "river"),
    ("island", "wd:Q23442", "isla", "island"),
    (
        "admin1",
        "wd:Q10864048",
        "división administrativa de primer nivel",
        "first-level administrative division",
    ),
    (
        "admin2",
        "wd:Q12357832",
        "división administrativa de segundo nivel",
        "second-level administrative division",
    ),
    ("municipality", "wd:Q15284", "municipio", "municipality"),
    ("municipality_es", "wd:Q15284", "municipio", "municipality"),
];

/// Claims to items.
const ITEM_PREDICATES: &[&str] = &[
    "directed_by",
    "written_by",
    "capital",
    "country",
    "located_in",
    "continent",
    "currency",
    "official_language",
    "born_in",
    "died_in",
    "nationality",
    "occupation",
    "mouth",
    "body_of_water",
];

/// Literal claims.
const LITERAL_PREDICATES: &[&str] = &[
    "published",
    "born_on",
    "died_on",
    "symbol",
    "atomic_number",
    "population",
    "speakers",
    "area",
    "length",
    "elevation",
];

/// What a build did, for the report.
pub(crate) struct Report {
    pub(crate) lines: Vec<String>,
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

/// The four files of a snapshot, read.
struct Snapshot<'a> {
    date: String,
    /// item → (sitelinks, kinds)
    items: BTreeMap<&'a str, (u32, Vec<&'a str>)>,
    names: Names<'a>,
    claims: Vec<(&'a str, &'a str, &'a str)>,
    literals: Vec<(&'a str, &'a str, &'a str)>,
}

struct Texts {
    entities: String,
    names: String,
    claims: String,
    literals: String,
}

fn read_snapshot(t: &Texts) -> Result<Snapshot<'_>, String> {
    let date =
        snapshot_date(&t.entities).ok_or("entities.tsv: no snapshot date on its first line")?;
    let mut items: BTreeMap<&str, (u32, Vec<&str>)> = BTreeMap::new();
    for f in rows(&t.entities, "entities.tsv", 3)? {
        if !KINDS.iter().any(|k| k.0 == f[1]) {
            return Err(format!("entities.tsv: unknown kind `{}`", f[1]));
        }
        let sitelinks = f[2]
            .parse()
            .map_err(|_| format!("entities.tsv: bad sitelinks `{}`", f[2]))?;
        let entry = items.entry(f[0]).or_insert((sitelinks, Vec::new()));
        entry.1.push(f[1]);
    }
    let mut names: Names<'_> = BTreeMap::new();
    for f in rows(&t.names, "names.tsv", 4)? {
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
    for f in rows(&t.claims, "claims.tsv", 3)? {
        if !ITEM_PREDICATES.contains(&f[1]) || !is_item(f[2]) {
            return Err(format!("claims.tsv: bad claim `{}`", f.join(" ")));
        }
        claims.push((f[0], f[1], f[2]));
    }
    let mut literals = Vec::new();
    for f in rows(&t.literals, "literals.tsv", 3)? {
        if !LITERAL_PREDICATES.contains(&f[1]) || f[2].is_empty() {
            return Err(format!("literals.tsv: bad literal `{}`", f.join(" ")));
        }
        literals.push((f[0], f[1], f[2]));
    }
    Ok(Snapshot {
        date,
        items,
        names,
        claims,
        literals,
    })
}

/// The pack's head: manifest, source, predicates, the classes.
fn head(date: &str) -> String {
    let mut source = String::new();
    let _ = write!(
        source,
        "[pack]\nid = \"entities\"\nversion = {quoted}\ntitle = \"Entities (Wikidata)\"\n\
         languages = [\"es\", \"en\"]\nlicense = \"CC0-1.0\"\n\
         notice = \"Works, places, people, chemical elements, languages, rivers and islands \
         from Wikidata (https://www.wikidata.org), CC0 1.0; snapshot of {date}.\"\n\
         date = {quoted}\nsource = \"wikidata\"\nrole = \"entities\"\n\n\
         [[source]]\nname = \"wikidata\"\nkind = \"pack\"\nlicense = \"CC0-1.0\"\n\
         url = \"https://www.wikidata.org\"\n\n",
        quoted = quoted(date),
    );
    for name in std::iter::once("instance_of")
        .chain(ITEM_PREDICATES.iter().copied())
        .chain(LITERAL_PREDICATES.iter().copied())
    {
        let _ = write!(source, "[[predicate]]\nname = {}\n\n", quoted(name));
    }
    let mut classes = BTreeSet::new();
    for (_, id, es, en) in KINDS {
        if classes.insert(*id) {
            let _ = write!(
                source,
                "[[concept]]\nid = {}\nkind = \"class\"\nes = [{{ lemma = {}, pos = \"name\" }}]\n\
                 en = [{{ lemma = {}, pos = \"name\" }}]\n\n",
                quoted(id),
                quoted(es),
                quoted(en)
            );
        }
    }
    source
}

/// Other names kept per concept and language, beyond its name.
const ALIASES: usize = 3;

/// One concept's lexeme lists, Spanish then English: names before other
/// names, then the short titles of a work; one per spelling, a spelling
/// kept once across both languages (the entity queries read both, and a
/// name falls back to the other language), at most [`ALIASES`] other names.
fn lexemes(
    by_lang: &BTreeMap<&str, Vec<(&str, String)>>,
    rank: usize,
    work: bool,
) -> [Vec<String>; 2] {
    // Names of both languages first, so that another name never takes the
    // place of a name ("Alien" is the English name and a Spanish alias).
    let langs = ["es", "en"];
    let mut seen: BTreeSet<String> = BTreeSet::new();
    let mut lists: [Vec<String>; 2] = [Vec::new(), Vec::new()];
    let lexeme = |pos: &str, text: &str| {
        format!(
            "{{ lemma = {}, pos = \"{pos}\", rank = {rank} }}",
            quoted(text)
        )
    };
    for (list, lang) in lists.iter_mut().zip(langs) {
        for (pos, text) in by_lang.get(lang).into_iter().flatten() {
            if *pos == "name" && !key(text).is_empty() && seen.insert(text.to_lowercase()) {
                list.push(lexeme("name", text));
            }
        }
    }
    for (list, lang) in lists.iter_mut().zip(langs) {
        let entries = by_lang.get(lang).cloned().unwrap_or_default();
        let shorts: Vec<String> = entries
            .iter()
            .filter(|_| work)
            .filter_map(|(_, t)| short_title(t).map(str::to_owned))
            .collect();
        let others = entries
            .into_iter()
            .filter(|(pos, _)| *pos == "alias")
            .map(|(_, t)| t)
            .chain(shorts);
        let mut aliases = 0;
        for text in others {
            if aliases == ALIASES {
                break;
            }
            if !key(&text).is_empty() && seen.insert(text.to_lowercase()) {
                list.push(lexeme("alias", &text));
                aliases += 1;
            }
        }
    }
    lists
}

/// Adds a person's family name (the last word of their Spanish or English
/// name, four letters or more) as another name, once.
fn add_surname(
    lists: &mut [Vec<String>; 2],
    by_lang: Option<&BTreeMap<&str, Vec<(&str, String)>>>,
    rank: usize,
) {
    let Some(by_lang) = by_lang else { return };
    let label = ["es", "en"]
        .iter()
        .filter_map(|l| by_lang.get(l))
        .flat_map(|v| v.iter())
        .find(|(pos, _)| *pos == "name")
        .map(|(_, t)| t.as_str());
    let Some(label) = label else { return };
    let Some(last) = label.split_whitespace().last() else {
        return;
    };
    if last == label
        || last.chars().count() < 4
        || !last.chars().next().is_some_and(char::is_uppercase)
    {
        return;
    }
    let entry = format!(
        "{{ lemma = {}, pos = \"alias\", rank = {rank} }}",
        quoted(last)
    );
    let taken = lists
        .iter()
        .flatten()
        .any(|w| w.contains(&format!("lemma = {},", quoted(last))));
    if !taken {
        lists[0].push(entry);
    }
}

/// The notice beside the pack, as its licence and sources ask.
fn write_notice(out: &Path, date: &str) -> Result<(), String> {
    let path = out.with_extension("NOTICE");
    std::fs::write(
        &path,
        format!(
            "Works, places, people, chemical elements, languages, rivers and islands from \
             Wikidata (https://www.wikidata.org), CC0 1.0; snapshot of {date}.\n"
        ),
    )
    .map_err(|e| format!("{}: {e}", path.display()))
}

/// The concepts of the pack: every selected item, most popular first, then
/// every item a claim points at; those with no usable name are left out.
fn concepts<'a>(snap: &Snapshot<'a>, source: &mut String) -> (BTreeSet<&'a str>, usize) {
    let mut order: Vec<&str> = snap.items.keys().copied().collect();
    order.sort_by_key(|q| {
        (
            std::cmp::Reverse(snap.items[q].0),
            q[1..].parse::<u64>().unwrap_or(0),
        )
    });
    let pointed: BTreeSet<&str> = snap
        .claims
        .iter()
        .map(|c| c.2)
        .filter(|q| !snap.items.contains_key(q))
        .collect();
    let mut written = BTreeSet::new();
    let mut nameless = 0;
    let all = order
        .iter()
        .copied()
        .enumerate()
        .chain(pointed.iter().map(|q| (NAMES_ONLY_RANK, *q)));
    for (rank, item) in all {
        let work = snap
            .items
            .get(item)
            .is_some_and(|(_, kinds)| kinds.iter().any(|k| matches!(*k, "film" | "book")));
        let person = snap
            .items
            .get(item)
            .is_some_and(|(_, kinds)| kinds.contains(&"person"));
        let mut lists = snap
            .names
            .get(item)
            .map_or_else(Default::default, |n| lexemes(n, rank, work));
        // A person is also asked about by family name ("Gaudí" for Antoni
        // Gaudí): the last word of the name, beside the others.
        if person {
            add_surname(&mut lists, snap.names.get(item), rank);
        }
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
    (written, nameless)
}

/// How many claims of a predicate an item keeps: the ones a reply lists.
fn most(predicate: &str) -> usize {
    match predicate {
        "occupation" => 3,
        "located_in" | "nationality" | "born_in" | "died_in" => 2,
        _ => usize::MAX,
    }
}

/// One literal per item and predicate: the earliest date (a first release,
/// a birth), else the first value.
fn earliest<'a>(literals: &[(&'a str, &'a str, &'a str)]) -> Vec<(&'a str, &'a str, &'a str)> {
    let mut best: BTreeMap<(&str, &str), &str> = BTreeMap::new();
    for &(s, p, v) in literals {
        best.entry((s, p))
            .and_modify(|old| {
                if matches!(p, "published" | "born_on" | "died_on") && date_key(v) < date_key(old) {
                    *old = v;
                }
            })
            .or_insert(v);
    }
    best.into_iter().map(|((s, p), v)| (s, p, v)).collect()
}

/// A date's order: years before 1 are negative.
fn date_key(date: &str) -> (i64, String) {
    let (sign, rest) = date.strip_prefix('-').map_or((1, date), |r| (-1, r));
    let year: i64 = rest
        .split('-')
        .next()
        .and_then(|y| y.parse().ok())
        .unwrap_or(0);
    (sign * year, rest.to_owned())
}

/// Builds the pack from the snapshot in `dir` into `out`.
pub(crate) fn build(dir: &Path, out: &Path) -> Result<Report, String> {
    let read = |name: &str| {
        std::fs::read_to_string(dir.join(name))
            .map_err(|e| format!("{}: {e}", dir.join(name).display()))
    };
    let texts = Texts {
        entities: read("entities.tsv")?,
        names: read("names.tsv")?,
        claims: read("claims.tsv")?,
        literals: read("literals.tsv")?,
    };
    let snap = read_snapshot(&texts)?;
    let mut source = head(&snap.date);
    let (written, nameless) = concepts(&snap, &mut source);

    // Claims between written concepts only; literals of written items.
    let mut lines: Vec<String> = Vec::new();
    let mut claim = |s: &str, p: &str, value: String| {
        let id = lines.len() + 1;
        lines.push(format!(
            "  {{ id = {id}, s = \"wd:{s}\", p = \"{p}\", {value} }},"
        ));
    };
    // An item's kinds are not written: no question asks for them, and the
    // property asked for decides what a name may be.
    let mut dropped = 0;
    let mut per: BTreeMap<(&str, &str), usize> = BTreeMap::new();
    for (s, p, o) in &snap.claims {
        let n = per.entry((s, p)).or_default();
        if !written.contains(s) || !written.contains(o) || *n >= most(p) {
            dropped += 1;
            continue;
        }
        *n += 1;
        claim(s, p, format!("o = \"wd:{o}\""));
    }
    for (s, p, v) in earliest(&snap.literals) {
        if written.contains(s) {
            claim(s, p, format!("literal = {}", quoted(v)));
        } else {
            dropped += 1;
        }
    }
    source.push_str("[relations]\nclaims = [\n");
    source.push_str(&lines.join("\n"));
    source.push_str("\n]\n");

    build_file(&source, out).map_err(|e| e.to_string())?;
    write_notice(out, &snap.date)?;
    Ok(Report {
        lines: vec![
            format!(
                "snapshot {}: {} items, {} claims, {} literals",
                snap.date,
                snap.items.len(),
                snap.claims.len(),
                snap.literals.len()
            ),
            format!(
                "concepts written: {} (selected and pointed at)",
                written.len()
            ),
            format!("DROPPED items with no Spanish or English name: {nameless}"),
            format!("DROPPED claims and literals to or from an item left out: {dropped}"),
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
        assert!(rows("# c\nQ1\tfilm\t3\n", "e", 3).is_ok());
        assert!(rows("Q1\tfilm\n", "e", 3).is_err());
        assert!(rows("x1\tfilm\t3\n", "e", 3).is_err());
        assert_eq!(quoted("a \"b\" \\ c"), r#""a \"b\" \\ c""#);
    }
}

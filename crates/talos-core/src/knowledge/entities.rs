//! The entity queries (ADR 0019): over the attached entities packs only,
//! never over the concept stores, so that a film called "Alien" is not a
//! sense of the word "alien". A name leads to the things it names, most
//! popular first (a sense's `rank` is the entity's place in the pack's
//! popularity order, 0 the most linked); a thing to its claims and to its
//! name in a language.

use rusqlite::params;

use super::inflect::key;
use super::query::ConceptId;
use super::schema::sql_error;
use super::store::Knowledge;
use crate::{Error, Lang};

impl Knowledge {
    /// Whether an entities pack is attached.
    #[must_use]
    pub fn has_entities(&self) -> bool {
        !self.entities.is_empty()
    }

    /// The version of the first attached entities pack: its snapshot date
    /// (`2026-12-01`), which a reply about a changing figure names.
    #[must_use]
    pub fn entities_version(&self) -> Option<&str> {
        let db = self.entities.first()?;
        self.packs()
            .iter()
            .find(|p| p.id == db.name)
            .map(|p| p.version.as_str())
    }

    /// The things a typed name names, in either language, as a name or as
    /// another name, most popular first; one per thing.
    ///
    /// # Errors
    ///
    /// [`Error::Knowledge`] when a database cannot be read.
    pub fn entities_named(&self, text: &str) -> Result<Vec<ConceptId>, Error> {
        Ok(self
            .entities_named_ranked(text)?
            .into_iter()
            .map(|(_, c)| c)
            .collect())
    }

    /// [`Self::entities_named`] with each thing's popularity rank (0 the
    /// most linked), to tell a close tie from a clear favourite.
    ///
    /// # Errors
    ///
    /// [`Error::Knowledge`] when a database cannot be read.
    pub fn entities_named_ranked(&self, text: &str) -> Result<Vec<(i64, ConceptId)>, Error> {
        let form = key(text);
        if form.is_empty() || self.entities.is_empty() {
            return Ok(Vec::new());
        }
        self.with(|conn| {
            let mut found: Vec<(i64, ConceptId)> = Vec::new();
            for db in &self.entities {
                let mut statement = conn
                    .prepare_cached(&format!(
                        "SELECT s.concept_id, MIN(s.rank) FROM {s}.form f \
                         JOIN {s}.sense s ON s.lexeme_id = f.lexeme_id \
                         WHERE f.form = ?1 GROUP BY s.concept_id",
                        s = db.schema
                    ))
                    .map_err(|e| sql_error(&e))?;
                let rows = statement
                    .query_map(params![form], |row| {
                        Ok((row.get::<_, i64>(1)?, ConceptId(row.get(0)?)))
                    })
                    .map_err(|e| sql_error(&e))?;
                for row in rows {
                    let (rank, id) = row.map_err(|e| sql_error(&e))?;
                    if !found.iter().any(|(_, c)| *c == id) {
                        found.push((rank, id));
                    }
                }
            }
            found.sort();
            Ok(found)
        })
    }

    /// How the pack writes a typed name for each thing it names ("El
    /// Señor de los Anillos" for "el señor de los anillos"): the lemmas
    /// whose form is the typed name's, most popular thing first, a name
    /// before another name; one per thing.
    ///
    /// # Errors
    ///
    /// [`Error::Knowledge`] when a database cannot be read.
    pub fn entities_written(&self, text: &str) -> Result<Vec<(ConceptId, String)>, Error> {
        let form = key(text);
        if form.is_empty() || self.entities.is_empty() {
            return Ok(Vec::new());
        }
        self.with(|conn| {
            let mut found: Vec<(i64, bool, String, ConceptId)> = Vec::new();
            for db in &self.entities {
                let mut statement = conn
                    .prepare_cached(&format!(
                        "SELECT s.concept_id, s.rank, l.lemma, l.pos = 'alias' FROM {s}.form f \
                         JOIN {s}.lexeme l ON l.id = f.lexeme_id \
                         JOIN {s}.sense s ON s.lexeme_id = f.lexeme_id \
                         WHERE f.form = ?1",
                        s = db.schema
                    ))
                    .map_err(|e| sql_error(&e))?;
                let rows = statement
                    .query_map(params![form], |row| {
                        Ok((
                            row.get::<_, i64>(1)?,
                            row.get::<_, bool>(3)?,
                            row.get::<_, String>(2)?,
                            ConceptId(row.get(0)?),
                        ))
                    })
                    .map_err(|e| sql_error(&e))?;
                for row in rows {
                    found.push(row.map_err(|e| sql_error(&e))?);
                }
            }
            found.sort();
            let mut out: Vec<(ConceptId, String)> = Vec::new();
            for (_, _, lemma, id) in found {
                if !out.iter().any(|(c, _)| *c == id) {
                    out.push((id, lemma));
                }
            }
            Ok(out)
        })
    }

    /// Names close to a typed one, for "did you mean?" after a miss: every
    /// name of the entities packs within `max` edits (insertions, deletions,
    /// substitutions, swaps of two neighbours) of `text`, as the pack keys
    /// them. Closest first, then most popular; one per thing, with its
    /// distance, its popularity rank (0 the most linked) and the name as
    /// written that was close. A scan of every name: meant for the rare
    /// turn that missed.
    ///
    /// # Errors
    ///
    /// [`Error::Knowledge`] when a database cannot be read.
    pub fn entities_near(
        &self,
        text: &str,
        max: usize,
    ) -> Result<Vec<(usize, i64, ConceptId, String)>, Error> {
        let form = key(text);
        let target: Vec<char> = form.chars().collect();
        if target.is_empty() || self.entities.is_empty() {
            return Ok(Vec::new());
        }
        self.with(|conn| {
            let mut near: Vec<(usize, usize, i64)> = Vec::new();
            let mut scratch = Distance::default();
            for (db_index, db) in self.entities.iter().enumerate() {
                let mut statement = conn
                    .prepare_cached(&format!(
                        "SELECT form, lexeme_id FROM {s}.form WHERE length(form) BETWEEN ?1 AND ?2",
                        s = db.schema
                    ))
                    .map_err(|e| sql_error(&e))?;
                let shortest = i64::try_from(target.len().saturating_sub(max)).unwrap_or(i64::MAX);
                let longest = i64::try_from(target.len() + max).unwrap_or(i64::MAX);
                let mut rows = statement
                    .query(params![shortest, longest])
                    .map_err(|e| sql_error(&e))?;
                while let Some(row) = rows.next().map_err(|e| sql_error(&e))? {
                    let candidate = row.get_ref(0).map_err(|e| sql_error(&e))?;
                    let Ok(candidate) = candidate.as_str() else {
                        continue;
                    };
                    if let Some(d) = scratch.within(&target, candidate, max)
                        && d > 0
                    {
                        let lexeme: i64 = row.get(1).map_err(|e| sql_error(&e))?;
                        near.push((d, db_index, lexeme));
                    }
                }
            }
            // Closest, most popular, a name before another name (an alias).
            let mut found: Vec<(usize, i64, bool, ConceptId, String)> = Vec::new();
            for (distance, db_index, lexeme) in near {
                let db = &self.entities[db_index];
                let mut statement = conn
                    .prepare_cached(&format!(
                        "SELECT s.concept_id, s.rank, l.lemma, l.pos = 'alias' FROM {s}.sense s \
                         JOIN {s}.lexeme l ON l.id = s.lexeme_id WHERE s.lexeme_id = ?1",
                        s = db.schema
                    ))
                    .map_err(|e| sql_error(&e))?;
                let rows = statement
                    .query_map(params![lexeme], |row| {
                        Ok((
                            ConceptId(row.get(0)?),
                            row.get::<_, i64>(1)?,
                            row.get::<_, String>(2)?,
                            row.get::<_, bool>(3)?,
                        ))
                    })
                    .map_err(|e| sql_error(&e))?;
                for row in rows {
                    let (id, rank, lemma, alias) = row.map_err(|e| sql_error(&e))?;
                    found.push((distance, rank, alias, id, lemma));
                }
            }
            found.sort();
            let mut out: Vec<(usize, i64, ConceptId, String)> = Vec::new();
            for (distance, rank, _, id, lemma) in found {
                if !out.iter().any(|(_, _, c, _)| *c == id) {
                    out.push((distance, rank, id, lemma));
                }
            }
            Ok(out)
        })
    }

    /// The objects of `concept`'s claims with `predicate`, in claim order.
    ///
    /// # Errors
    ///
    /// [`Error::Knowledge`] when a database cannot be read.
    pub fn entity_objects(
        &self,
        concept: &ConceptId,
        predicate: &str,
    ) -> Result<Vec<ConceptId>, Error> {
        Ok(self
            .entity_claims(concept, predicate, "c.object")?
            .into_iter()
            .map(ConceptId)
            .collect())
    }

    /// The subjects of the claims whose object is `concept` with
    /// `predicate`: the inverse reading ("the works written by X"), most
    /// popular first; one per thing.
    ///
    /// # Errors
    ///
    /// [`Error::Knowledge`] when a database cannot be read.
    pub fn entity_subjects(
        &self,
        concept: &ConceptId,
        predicate: &str,
    ) -> Result<Vec<ConceptId>, Error> {
        self.with(|conn| {
            let mut found: Vec<(i64, ConceptId)> = Vec::new();
            for db in &self.entities {
                let mut statement = conn
                    .prepare_cached(&format!(
                        "SELECT c.subject, (SELECT MIN(s.rank) FROM {s}.sense s \
                         WHERE s.concept_id = c.subject) FROM {s}.claim c \
                         JOIN {s}.predicate p ON p.id = c.predicate \
                         WHERE c.object = ?1 AND p.name = ?2 AND c.negated = 0 \
                         AND c.retracted_at IS NULL",
                        s = db.schema
                    ))
                    .map_err(|e| sql_error(&e))?;
                let rows = statement
                    .query_map(params![concept.as_str(), predicate], |row| {
                        Ok((
                            row.get::<_, Option<i64>>(1)?.unwrap_or(i64::MAX),
                            ConceptId(row.get(0)?),
                        ))
                    })
                    .map_err(|e| sql_error(&e))?;
                for row in rows {
                    let (rank, id) = row.map_err(|e| sql_error(&e))?;
                    if !found.iter().any(|(_, c)| *c == id) {
                        found.push((rank, id));
                    }
                }
            }
            found.sort();
            Ok(found.into_iter().map(|(_, c)| c).collect())
        })
    }

    /// The things whose claim with `predicate` has the literal `value`
    /// (the element whose symbol is "Fe"), compared as written, case
    /// ignored; most popular first, one per thing. A scan of the claims
    /// (no index on literals): meant for the few predicates whose values
    /// name a thing, about 30 ms over the whole entities pack.
    ///
    /// # Errors
    ///
    /// [`Error::Knowledge`] when a database cannot be read.
    pub fn entities_with_literal(
        &self,
        predicate: &str,
        value: &str,
    ) -> Result<Vec<ConceptId>, Error> {
        self.with(|conn| {
            let mut found: Vec<(i64, ConceptId)> = Vec::new();
            for db in &self.entities {
                let mut statement = conn
                    .prepare_cached(&format!(
                        "SELECT c.subject, (SELECT MIN(s.rank) FROM {s}.sense s \
                         WHERE s.concept_id = c.subject) FROM {s}.claim c \
                         JOIN {s}.predicate p ON p.id = c.predicate \
                         WHERE p.name = ?1 AND c.literal = ?2 COLLATE NOCASE \
                         AND c.negated = 0 AND c.retracted_at IS NULL",
                        s = db.schema
                    ))
                    .map_err(|e| sql_error(&e))?;
                let rows = statement
                    .query_map(params![predicate, value], |row| {
                        Ok((
                            row.get::<_, Option<i64>>(1)?.unwrap_or(i64::MAX),
                            ConceptId(row.get(0)?),
                        ))
                    })
                    .map_err(|e| sql_error(&e))?;
                for row in rows {
                    let (rank, id) = row.map_err(|e| sql_error(&e))?;
                    if !found.iter().any(|(_, c)| *c == id) {
                        found.push((rank, id));
                    }
                }
            }
            found.sort();
            Ok(found.into_iter().map(|(_, c)| c).collect())
        })
    }

    /// The things with the largest (or, `least`, the smallest positive)
    /// numbers for `predicate`, in that order, ties by id in the same
    /// direction, for a superlative to rank (v0.9); a thing with two values
    /// comes twice; at most `limit` rows. A pack's `claim_figure` index
    /// holds them in this order, so only those rows are read; a pack built
    /// before it is scanned whole (about 40 ms).
    ///
    /// # Errors
    ///
    /// When a pack cannot be read.
    pub fn entities_by_figure(
        &self,
        predicate: &str,
        least: bool,
        limit: usize,
    ) -> Result<Vec<(ConceptId, f64)>, Error> {
        self.with(|conn| {
            let mut out: Vec<(ConceptId, f64)> = Vec::new();
            for db in &self.entities {
                let order = if least { "ASC" } else { "DESC" };
                let mut statement = conn
                    .prepare_cached(&format!(
                        "SELECT c.subject, CAST(c.literal AS REAL) AS v FROM {s}.claim c \
                         WHERE c.predicate = (SELECT id FROM {s}.predicate WHERE name = ?1) \
                         AND c.literal IS NOT NULL AND CAST(c.literal AS REAL) > 0 \
                         AND c.negated = 0 AND c.retracted_at IS NULL \
                         ORDER BY v {order}, c.subject {order} LIMIT ?2",
                        s = db.schema,
                    ))
                    .map_err(|e| sql_error(&e))?;
                let rows = statement
                    .query_map(
                        params![predicate, i64::try_from(limit).unwrap_or(i64::MAX)],
                        |row| Ok((row.get::<_, String>(0)?, row.get::<_, f64>(1)?)),
                    )
                    .map_err(|e| sql_error(&e))?;
                for row in rows {
                    let (subject, value) = row.map_err(|e| sql_error(&e))?;
                    out.push((ConceptId(subject), value));
                }
            }
            if self.entities.len() > 1 {
                // Several packs: the same order over all.
                out.sort_by(|(a, va), (b, vb)| {
                    let by = if least {
                        va.total_cmp(vb)
                    } else {
                        vb.total_cmp(va)
                    };
                    by.then_with(|| a.as_str().cmp(b.as_str()))
                });
                out.truncate(limit);
            }
            Ok(out)
        })
    }

    /// The things inside a container that pass a reading of their kind
    /// (v0.9, lists and superlatives), each with its popularity rank and
    /// the first value of a figure, most popular first; see [`Within`].
    /// One query per pack, so a country's thousands of places cost one
    /// pass over the reverse index.
    ///
    /// # Errors
    ///
    /// When a pack cannot be read.
    pub fn entities_within(&self, within: &Within<'_>) -> Result<Vec<Member>, Error> {
        self.with(|conn| {
            let mut found: std::collections::BTreeMap<String, Member> = std::collections::BTreeMap::new();
            for db in &self.entities {
                let s = &db.schema;
                let pred = |n: usize| format!("(SELECT id FROM {s}.predicate WHERE name = ?{n})");
                let live = "x.negated = 0 AND x.retracted_at IS NULL";
                let mut values: Vec<String> = Vec::new();
                let mut push = |v: &str| {
                    values.push(v.to_owned());
                    values.len()
                };
                let link = push(within.link);
                let mut places = String::new();
                for c in within.containers {
                    let n = push(c.as_str());
                    if !places.is_empty() {
                        places.push_str(", ");
                    }
                    places.push('?');
                    places.push_str(&n.to_string());
                }
                let base = if within.containers.is_empty() {
                    format!(
                        "SELECT DISTINCT x.subject AS id FROM {s}.claim x WHERE x.predicate = {} AND {live}",
                        pred(link)
                    )
                } else {
                    format!(
                        "SELECT DISTINCT x.subject AS id FROM {s}.claim x WHERE x.object IN ({places}) \
                         AND x.predicate = {} AND {live}",
                        pred(link)
                    )
                };
                let mut filters: Vec<String> = Vec::new();
                for (names, negated) in [(within.need, false), (within.lack, true)] {
                    for name in names {
                        let n = push(name);
                        filters.push(format!(
                            "{}EXISTS (SELECT 1 FROM {s}.claim x WHERE x.subject = m.id AND x.predicate = {} AND {live})",
                            if negated { "NOT " } else { "" },
                            pred(n)
                        ));
                    }
                }
                let figure = match within.figure {
                    Some(name) => {
                        let n = push(name);
                        format!(
                            "(SELECT x.literal FROM {s}.claim x WHERE x.subject = m.id AND x.predicate = {} \
                             AND {live} AND x.literal IS NOT NULL ORDER BY x.id LIMIT 1)",
                            pred(n)
                        )
                    }
                    None => "NULL".to_owned(),
                };
                let rank = if within.popular {
                    format!("(SELECT MIN(e.rank) FROM {s}.sense e WHERE e.concept_id = m.id)")
                } else {
                    "NULL".to_owned()
                };
                let sql = format!(
                    "SELECT m.id, {rank}, {figure} \
                     FROM ({base}) m{}{}",
                    if filters.is_empty() { "" } else { " WHERE " },
                    filters.join(" AND ")
                );
                let mut statement = conn.prepare_cached(&sql).map_err(|e| sql_error(&e))?;
                let rows = statement
                    .query_map(rusqlite::params_from_iter(values.iter()), |row| {
                        Ok(Member {
                            concept: ConceptId(row.get(0)?),
                            rank: row.get::<_, Option<i64>>(1)?.unwrap_or(i64::MAX),
                            figure: row.get(2)?,
                        })
                    })
                    .map_err(|e| sql_error(&e))?;
                for row in rows {
                    let member = row.map_err(|e| sql_error(&e))?;
                    found.entry(member.concept.as_str().to_owned()).or_insert(member);
                }
            }
            let mut out: Vec<Member> = found.into_values().collect();
            out.sort_by(|a, b| a.rank.cmp(&b.rank).then_with(|| a.concept.as_str().cmp(b.concept.as_str())));
            Ok(out)
        })
    }

    /// The literal values of `concept`'s claims with `predicate` (a year),
    /// in claim order.
    ///
    /// # Errors
    ///
    /// [`Error::Knowledge`] when a database cannot be read.
    pub fn entity_literals(
        &self,
        concept: &ConceptId,
        predicate: &str,
    ) -> Result<Vec<String>, Error> {
        self.entity_claims(concept, predicate, "c.literal")
    }

    fn entity_claims(
        &self,
        concept: &ConceptId,
        predicate: &str,
        column: &str,
    ) -> Result<Vec<String>, Error> {
        self.with(|conn| {
            let mut out: Vec<String> = Vec::new();
            for db in &self.entities {
                let mut statement = conn
                    .prepare_cached(&format!(
                        "SELECT {column} FROM {s}.claim c JOIN {s}.predicate p ON p.id = c.predicate \
                         WHERE c.subject = ?1 AND p.name = ?2 AND c.negated = 0 \
                         AND c.retracted_at IS NULL AND {column} IS NOT NULL ORDER BY c.id",
                        s = db.schema
                    ))
                    .map_err(|e| sql_error(&e))?;
                let rows = statement
                    .query_map(params![concept.as_str(), predicate], |row| row.get::<_, String>(0))
                    .map_err(|e| sql_error(&e))?;
                for row in rows {
                    let value = row.map_err(|e| sql_error(&e))?;
                    if !out.contains(&value) {
                        out.push(value);
                    }
                }
            }
            Ok(out)
        })
    }

    /// A thing's name: its name in `lang`, else its name in the other
    /// language (a pack keeps a spelling both languages share once), else
    /// another name, in `lang` first.
    ///
    /// # Errors
    ///
    /// [`Error::Knowledge`] when a database cannot be read.
    pub fn entity_name(&self, concept: &ConceptId, lang: Lang) -> Result<Option<String>, Error> {
        self.with(|conn| {
            let order = [
                (lang, "name"),
                (lang.other(), "name"),
                (lang, "alias"),
                (lang.other(), "alias"),
            ];
            for (l, pos) in order {
                for db in &self.entities {
                    let mut statement = conn
                        .prepare_cached(&format!(
                            "SELECT l.lemma FROM {s}.sense s JOIN {s}.lexeme l ON l.id = s.lexeme_id \
                             WHERE s.concept_id = ?1 AND l.lang = ?2 AND l.pos = ?3 \
                             ORDER BY s.rank, s.id LIMIT 1",
                            s = db.schema
                        ))
                        .map_err(|e| sql_error(&e))?;
                    let mut rows = statement
                        .query(params![concept.as_str(), l.code(), pos])
                        .map_err(|e| sql_error(&e))?;
                    if let Some(row) = rows.next().map_err(|e| sql_error(&e))? {
                        return Ok(Some(row.get(0).map_err(|e| sql_error(&e))?));
                    }
                }
            }
            Ok(None)
        })
    }
}

/// Bounded edit distance (optimal string alignment: insertions,
/// deletions, substitutions, swaps of two neighbours), with its rows kept
/// between calls.
#[derive(Debug, Default)]
struct Distance {
    candidate: Vec<char>,
    rows: [Vec<usize>; 3],
}

impl Distance {
    /// The distance from `a` to `b`, if it is at most `max`.
    fn within(&mut self, a: &[char], b: &str, max: usize) -> Option<usize> {
        // Lengths first: most names are too long or too short.
        let b_len = b.chars().count();
        if b_len.abs_diff(a.len()) > max {
            return None;
        }
        self.candidate.clear();
        self.candidate.extend(b.chars());
        let b = &self.candidate;
        let width = b.len() + 1;
        for row in &mut self.rows {
            row.clear();
            row.resize(width, 0);
        }
        let [before, previous, current] = &mut self.rows;
        for (j, cell) in previous.iter_mut().enumerate() {
            *cell = j;
        }
        for i in 1..=a.len() {
            current[0] = i;
            let mut best = i;
            for j in 1..width {
                let cost = usize::from(a[i - 1] != b[j - 1]);
                let mut d = (previous[j] + 1)
                    .min(current[j - 1] + 1)
                    .min(previous[j - 1] + cost);
                if i > 1 && j > 1 && a[i - 1] == b[j - 2] && a[i - 2] == b[j - 1] {
                    d = d.min(before[j - 2] + 1);
                }
                current[j] = d;
                best = best.min(d);
            }
            if best > max {
                return None;
            }
            std::mem::swap(before, previous);
            std::mem::swap(previous, current);
        }
        Some(previous[b.len()]).filter(|&d| d <= max)
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, reason = "tests")]
    use super::*;

    const SOURCE: &str = r#"
[pack]
id = "works-test"
version = "1"
title = "Works (test)"
languages = ["es", "en"]
license = "CC0-1.0"
notice = "Test data."
date = "2026-12-01"
source = "wikidata"
role = "entities"

[[source]]
name = "wikidata"
kind = "pack"

[[predicate]]
name = "directed_by"

[[predicate]]
name = "published"

[[concept]]
id = "wd:Q1"
kind = "entity"
es = [{ lemma = "Alien, el octavo pasajero", pos = "name", rank = 0 }, { lemma = "Alien", pos = "alias", rank = 0 }]
en = [{ lemma = "Alien", pos = "name", rank = 0 }]

[[concept]]
id = "wd:Q2"
kind = "entity"
es = [{ lemma = "Alien", pos = "name", rank = 5 }]
en = [{ lemma = "Alien", pos = "name", rank = 5 }]

[[concept]]
id = "wd:Q9"
kind = "entity"
es = [{ lemma = "Ridley Scott", pos = "name", rank = 1000 }]
en = [{ lemma = "Ridley Scott", pos = "name", rank = 1000 }]

[relations]
claims = [
  { id = 1, s = "wd:Q1", p = "directed_by", o = "wd:Q9" },
  { id = 2, s = "wd:Q1", p = "published", literal = "1979" },
]
"#;

    #[test]
    fn a_name_leads_to_things_and_their_claims() {
        let k = Knowledge::from_source(SOURCE).unwrap();
        assert!(k.has_entities());
        assert!(
            k.stores().is_empty(),
            "an entities pack is not a concept store"
        );
        let found = k.entities_named("alien").unwrap();
        assert_eq!(found, [ConceptId::new("wd:Q1"), ConceptId::new("wd:Q2")]);
        let director = k.entity_objects(&found[0], "directed_by").unwrap();
        assert_eq!(director, [ConceptId::new("wd:Q9")]);
        assert_eq!(
            k.entity_name(&director[0], Lang::Es).unwrap().as_deref(),
            Some("Ridley Scott")
        );
        assert_eq!(k.entity_literals(&found[0], "published").unwrap(), ["1979"]);
        assert_eq!(
            k.entity_subjects(&director[0], "directed_by").unwrap(),
            [ConceptId::new("wd:Q1")],
            "the inverse reading"
        );
        assert_eq!(
            k.entity_subjects(&director[0], "written_by").unwrap(),
            Vec::<ConceptId>::new()
        );
        assert_eq!(
            k.entity_name(&found[0], Lang::Es).unwrap().as_deref(),
            Some("Alien, el octavo pasajero")
        );
        assert_eq!(
            k.entities_named("guitarra").unwrap(),
            Vec::<ConceptId>::new()
        );
        assert!(
            k.lookup("alien", Lang::En).unwrap().is_none(),
            "not a word's sense"
        );
    }

    #[test]
    fn the_distance_counts_edits_and_swaps_and_stops_past_the_bound() {
        let mut d = Distance::default();
        let a: Vec<char> = "interestellar".chars().collect();
        assert_eq!(d.within(&a, "interstellar", 2), Some(1));
        let a: Vec<char> = "cristopher nolan".chars().collect();
        assert_eq!(d.within(&a, "christopher nolan", 2), Some(1));
        let a: Vec<char> = "trianic".chars().collect();
        assert_eq!(d.within(&a, "titanic", 2), Some(2));
        let a: Vec<char> = "abc".chars().collect();
        assert_eq!(d.within(&a, "bac", 1), Some(1), "a swap is one edit");
        assert_eq!(d.within(&a, "xyz", 2), None);
        assert_eq!(d.within(&a, "abcdef", 2), None, "too long to be near");
        assert_eq!(d.within(&a, "abc", 0), Some(0));
    }
}

/// What [`Knowledge::entities_within`] reads: the things that `link` ties
/// to one of `containers` (or every thing that has `link`, with none),
/// that have every predicate of `need` and none of `lack`.
#[derive(Debug, Clone, Copy)]
pub struct Within<'a> {
    /// The places looked inside; none for the world.
    pub containers: &'a [ConceptId],
    /// The predicate from a member to the container.
    pub link: &'a str,
    /// Predicates every member has.
    pub need: &'a [&'a str],
    /// Predicates no member has.
    pub lack: &'a [&'a str],
    /// The predicate whose first literal is each member's figure.
    pub figure: Option<&'a str>,
    /// Whether each member's popularity rank is read (a list's order); a
    /// ranking by figure does without, which saves a lookup per member.
    pub popular: bool,
}

/// One thing of [`Knowledge::entities_within`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Member {
    /// The thing.
    pub concept: ConceptId,
    /// Its place in the pack's popularity order (lower is more popular).
    pub rank: i64,
    /// The figure asked for, as stored.
    pub figure: Option<String>,
}

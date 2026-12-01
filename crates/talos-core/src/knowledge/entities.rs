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
            Ok(found.into_iter().map(|(_, c)| c).collect())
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
}

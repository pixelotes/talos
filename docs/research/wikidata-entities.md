# Spike: an entities pack from Wikidata

Date: 2026-12-01. Branch `spike/wikidata-entities`. Code in
[`spikes/wikidata-entities/`](../../spikes/wikidata-entities/README.md); the
data it pulled is not in the repository.

ROADMAP "After 1.0" lists *an entities pack from Wikidata — places, people,
works* ("a pack to build, not a redesign"). This spike measures what such a
pack would weigh, what it would cover, how ambiguous its names are and what a
lookup costs, before any design is written.

## Method

- **Selection** (popularity by Wikipedia sitelinks, direct `P31` only):

  | Group | Selection | Entities |
  |---|---|---|
  | country | sovereign state (`Q3624078`) | 202 |
  | city | population ≥ 100 000, a country, coordinates, ≥ 15 sitelinks | 16 180 |
  | person | human, ≥ 40 sitelinks | 19 629 |
  | book | literary work, ≥ 10 sitelinks | 5 622 |
  | film | film, ≥ 20 sitelinks | 9 059 |
  | **all** | | **50 692** |

- **Properties** (18): country `P36` capital, `P38` currency, `P37` official
  language, `P1082` population, `P30` continent; city `P17` country, `P1082`,
  `P131` located in; person `P569`/`P570` born/died, `P19` place of birth,
  `P27` citizenship, `P106` occupation; book `P50` author, `P577` published;
  film `P57` director, `P577`.
- **Labels and aliases** in Spanish and English, folded as Talos folds text
  (lower case, no accents, `ñ` → `n`).
- **Source**: SPARQL. The Wikidata Query Service times out on bulk queries
  (all humans by sitelinks); QLever (`qlever.dev/api/wikidata`, University of
  Freiburg) answers them in about a second. The whole extraction took
  3.5 minutes.
- **Stand-in pack**: SQLite, three tables (`entity`, `name` indexed by form,
  `claim` indexed by entity and property), `VACUUM`ed. Not the real pack
  schema (KNOWLEDGE.md), close enough to size it.

## Results

| Measure | Value |
|---|---|
| Pack size | **27.6 MB** (545 bytes per entity) |
| Compressed (`zstd -19`) | **9.1 MB** |
| Entities referenced but not in the pack (need at least a name) | 16 455, mostly places of birth (7 269), directors (2 911), occupations (2 520), regions (1 925); about +2–3 MB as label-only rows |
| Spanish label present | country 100 %, person 97 %, city 91 %, film 91 %, book 80 % |
| Property present | capital 100 %, country of a city 100 %, birth date 100 %, birthplace 98 %, director 100 %, author 94 %, publication date of a book 79 % |
| Distinct name forms | 169 278 |
| Forms naming more than one entity | 4 647 (**2.7 %**), mostly places: "santiago" 9, "condado de washington" 9, "leon" 8, "la paz" 7, "san jose" 7 |
| Lookup: name → most popular entity → one property | **6 µs** warm, on an Apple-silicon Mac, read-only, `immutable`, 256 KB cache (as Talos opens packs) |

Sample answers from the stand-in pack: *Cien años de soledad* → Gabriel
García Márquez; Miguel de Cervantes → born in Alcalá de Henares; Lyon →
519 127 inhabitants; Oporto → Portugal; Córdoba (most popular) → España.

Memory: KNOWLEDGE.md already measured an 80 MB pack (the Wiktionary
dictionary) at +0.3 MB of resident memory; SQLite reads pages on demand and
Talos caps each pack's cache at 256 KB. A pack of this size costs disk, not
RAM.

## What it showed

1. **Size is a non-issue.** ~30 MB on disk (~10 MB to download) for 50 000
   popular entities, plus names for what they point at. Doubling the
   selection doubles it; the Pi's SD card does not care.
2. **Lookups are index reads.** A few microseconds warm; on a Pi 3 with a
   cold SD card, expect milliseconds per first touch. To be measured on the
   board (ROADMAP v1.0).
3. **Ambiguity is small and of the known kind.** 2.7 % of names, nearly all
   places; the most popular sense plus "which one?" (as `timezones` already
   does for "Córdoba") covers it.
4. **The hard part is naming, not storage.** Misses in the samples:
   - an entity of several groups (Australia is a sovereign state *and* has a
     population and coordinates): the stand-in kept one kind and lost the
     capital. An entity must keep every kind it has;
   - partial names: "Cervantes" alone, "Alien" for *Alien, el octavo
     pasajero*. Needs surname and short-title forms, ranked by popularity;
   - English labels QLever dropped for some films (88 % present): a real
     build should read the JSON dump, where labels are exact;
   - direct `P31` only: films typed as a subclass of film are missed. The
     real selection needs the class closure (`P31/P279*`), done at build
     time.
5. **Values point outside the selection.** Places of birth, directors,
   occupations: a second tier of label-only entities (no claims) is needed,
   or answers say "Q2597249".
6. **Freshness.** Population, heads of state change. Answers should carry
   the snapshot date ("según Wikidata, noviembre de 2026"), and the most
   volatile properties (office holders) left out.
7. **Licence.** Wikidata is CC0: the pack can ship without obligations.

## Second pass: more kinds (2026-12-01, at the owner's request)

Added to the same stand-in pack, which now keeps every kind an entity has
(Australia is a country and a city; Mallorca an island and a city):

| Group | Selection | Entities | Properties |
|---|---|---|---|
| element | chemical element with an atomic number | 164 | symbol, atomic number, mass, discoverer, discovery date |
| language | living or natural language, ≥ 30 sitelinks | 617 | countries, speakers, ISO 639-1, family, script |
| river | river, ≥ 20 sitelinks | 2 044 | mouth, length, countries, source |
| island | island, ≥ 20 sitelinks | 1 511 | country, area, body of water, population |
| admin1 | first-level division (`P31/P279*` `Q10864048`), with a Spanish Wikipedia article | 4 354 | country, capital, population, area |
| admin2 | second-level division (`Q12357832`), Spanish article, ≥ 20 sitelinks | 21 872 | country, capital, located in, population, area |
| municipality | municipality (`Q15284`), Spanish article, ≥ 40 sitelinks | 39 905 | country, located in, population, area, elevation |
| municipality_es | every municipality of Spain with a Spanish article | 8 345 | the same |

Sitelinks alone are a poor popularity signal for municipalities: French and
Italian communes have articles in many bot-made wikis (88 043
municipalities have ≥ 30 sitelinks). Requiring an article in the Spanish
Wikipedia keeps the selection close to what a Spanish speaker asks about.

| Measure | First pass | With elements, languages, rivers, islands | With divisions and municipalities |
|---|---|---|---|
| Distinct entities | 50 692 | 55 028 | **112 800** (14 962 in more than one group) |
| Pack | 27.6 MB | 29.6 MB | **56.7 MB** (437 bytes per entity) |
| `zstd -19` | 9.1 MB | 9.8 MB | **18.8 MB** |
| Names shared by several entities | 2.7 % | 2.9 % | 3.6 % (US counties: "condado de Washington" 30; French communes: "Saint-Pierre" 35) |
| Lookup, warm | 6 µs | 7 µs | 8 µs |

Samples: oro → Au; hierro → 26; helio → Lockyer, Janssen, Ramsay; euskera →
Francia, España; Nilo → 6 650 km; Tajo → España, Portugal; Madeira →
capital Funchal; Texas → Austin; Baviera → Múnich; Ronda → provincia de
Málaga; Cangas de Onís → 87 m. Shared names resolve to the most linked
reading: "Lugo" and "Albacete" give the city, with the province second
("provincia de Lugo" names the province). The Ebro flows into the
Mediterranean, which no group holds: the label-only tier is needed for seas
too.

The divisions and municipalities double the pack. 56.7 MB was above the
40 MB budget of ADR 0019, which the owner raised to 60 MB; its cost is disk (memory stays at a 256 KB page
cache per pack). Ways back under it, if wanted: second-level divisions at
≥ 30 sitelinks, municipalities at ≥ 60 outside Spain, Spanish and English
names only (no other aliases), or two packs (entities and places) so that
either can be installed alone.

## Recommendation

Feasible and cheap at run time. Worth an ADR when taken up, settling:

- **Build source**: the weekly JSON dump, streamed on the developer's
  machine (> 100 GB compressed), not SPARQL; deterministic like the other
  packs.
- **Selection**: by sitelinks per group with the class closure; a label-only
  tier for referenced entities.
- **Properties**: 15–20 hand-picked, bilingual question patterns each;
  volatile ones excluded; every answer dated.
- **Names**: labels, aliases, surnames of people, short titles of works;
  ranked by sitelinks; "which one?" on close ties.
- **Skill**: an `entities` skill (one intent per property family, or one
  intent with a `property` slot), its own held-out battery.
- **Overlap**: `timezones`' hand-made gazetteer could later be generated from
  the same source; `wikipedia` stays the network source for prose.

# 0019. An entities pack from Wikidata, in the knowledge schema

- Status: Accepted
- Date: 2026-12-01

## Context

People ask an assistant short factual questions about named things: the
capital of a country, who wrote a book, when or where someone was born, how
many people live in a city, who directed a film. Talos answers none of them
offline today; `wikipedia` quotes an article's opening, and only with the
network.

Wikidata holds these facts as structured, bilingual data under CC0. The
ROADMAP notes "an entities pack from Wikidata — places, people, works" after
1.0, "a pack to build, not a redesign". Three constraints shape it:

- **No run-time dependency on a service.** An API that changes or disappears
  must not force a new binary (the reason weather and timers stay out of the
  engine). Data that ages is replaced by installing a newer pack.
- **Small hardware** (DESIGN.md §8): a Raspberry Pi 3 with an SD card.
- **No language model** (ADR 0012): answers are templates over stored
  values, never generated text.

The spike of 2026-12-01 ([research](../research/wikidata-entities.md))
pulled 50 692 popular entities (countries, cities, people, books, films) with
18 properties and Spanish and English names: a 27.6 MB stand-in SQLite pack
(9.1 MB under zstd), 2.7 % of names shared by several entities (nearly all
places), 6 µs per name-to-property lookup warm. An 80 MB pack had already
been measured at +0.3 MB of resident memory (KNOWLEDGE.md). Size and speed
are not the problem; naming is: an entity of several kinds, partial names
("Cervantes", "Alien"), values that point at entities outside the selection,
and facts that change.

## Decision

**An optional pack, in the existing schema.** `entities.talospack`, built and
distributed like the other packs (ADR 0006), licence CC0 recorded in its
manifest. No schema change:

- Each entity is a `concept` with id `wd:Q…` and kind `entity`; every
  class it belongs to (country, city, human, literary work, film…) is an
  `instance_of` claim, so an entity keeps all its kinds.
- Its names are `lexeme`s of part of speech `name` with their `form`s
  (the match form), linked by `sense`s whose `rank` is the entity's
  Wikipedia sitelink count: the most linked entity is the default reading of
  a shared name.
- Facts are `claim`s: an entity object (`capital` → `wd:Q3114`) or a
  `literal` (a population, a date). A dated fact (population, area) carries
  `valid_from` from its Wikidata "point in time"; the snapshot date is in the
  manifest.
- Entities that the selected facts point at but that are not selected
  themselves (a small town of birth, a director, an occupation) are a
  **label-only tier**: a concept and its names, no claims, so an answer can
  name them.

**Built from a dated SPARQL snapshot, read strictly.** As for the Spanish
descriptions already in the vocabulary pack (`tools/pack/src/wikidata.rs`):
SPARQL exports from QLever (`qlever.dev/api/wikidata`, which answers the
bulk queries the Wikidata Query Service times out on), one plain query per
group and per property, no aggregation (the spike lost labels to it),
written as TSV with the query and its date in a header. `tools/pack` reads
them strictly (a truncated export is an error, never data) and builds the
pack deterministically (`VACUUM INTO`, sorted input). The exports are kept
outside the repository with their checksums recorded in
`knowledge/sources/README.md`; at tens of MB they do not belong in git. The
full JSON dump is the fallback if QLever stops serving.

**Selection by popularity, with the class closure.** Per group, entities
whose `P31/P279*` reaches the group's class (so films typed as a kind of
film count), with at least a group's threshold of sitelinks. Target: 50 000
to 150 000 entities, **at most 150 MB** on disk (raised from 40 MB, then
60 MB, by the owner on 2026-12-01; see the amendments). Thresholds are recorded in
the manifest.

**A short, hand-picked list of properties.** About sixteen, each with
question patterns in both languages: capital, country, population, area,
continent, currency, official language, located in; born on, died on, born
in, died in, nationality, occupation; author, director, publication date.
**Volatile properties are left out**: office holders (heads of state and of
government, mayors), current team or employer. Every answer whose value can
change names the source and the date ("Lyon tiene 519 127 habitantes, según
Wikidata (2026)").

**Names beyond the label.** Labels and aliases in both languages, plus forms
generated at build time and ranked below them: a person's family name
(`P734`) and the last word of a multi-word name; a work's title before a
subtitle (`Alien` for *Alien, el octavo pasajero*); a city without its
country qualifier. When the two most linked readings of a name are within a
factor of three of each other (ten from v0.8, amendment below), Talos asks which one (as `timezones` does for
"Córdoba"); otherwise it takes the most linked and says which it took.

**One skill, one intent per question family.** An `entities` skill with
intents grouped by what is asked: `entities.place` (capital, country,
located in, continent), `entities.figure` (population, area), `entities.life`
(born, died, nationality, occupation), `entities.work` (author, director,
date), `entities.money_language` (currency, official language). Rules carry
the property as a fixed slot; the subject is a `term` capture resolved
against the pack. A question about an entity the pack does not hold goes on
as today (`wikipedia` with the network, the reflector without it). Its own
held-out battery, `evals/entities.{es,en}.jsonl`, written before the
manifests, as the independence rule asks.

**Not in this decision**: reasoning over these facts (the `relations`
skill), teaching or correcting them, prose descriptions, updating a pack
from the network at run time.

## Amendment (2026-12-01)

At the owner's request the selection also takes chemical elements,
languages, rivers, islands, first- and second-level administrative
divisions and municipalities (the latter two with an article in the Spanish
Wikipedia, every municipality of Spain included). Measured in the spike's
second pass: 112 800 entities, a 56.7 MB pack (18.8 MB compressed). The
owner raised the budget from 40 MB to 60 MB to keep that selection whole;
the cost is disk only (memory stays at a 256 KB page cache per pack).

## Consequences

- Talos answers a large class of factual questions offline, with no change
  to the binary when the data is refreshed: a new pack replaces the old.
- Disk grows by up to 150 MB for those who install the pack; memory by
  about one megabyte (measured: 10.5 MB without packs, 11.6 MB with the
  entities pack, 12.0 MB with every pack) (a 256 KB page cache per pack); the binary not at all
  beyond the skill's code and manifest.
- The pack occupies one of the ten attachable databases.
- Answers about changing facts are dated and can be stale; the date says so.
- We owe: the builder and its strict reader in `tools/pack`, the name
  generation, the skill, the battery, and a measurement on the Raspberry Pi
  of a cold lookup from the SD card (ROADMAP v1.0) before the budget is
  claimed.
- `timezones`' hand-written gazetteer could later be generated from the same
  snapshot; that is a separate decision.

## Implementation notes (first cut, 2026-12-01)

- **Films and books only**, one intent, `entities.work` (director, author),
  in the skill `entities`; the other families come as their own intents.
- **The store**: a pack whose manifest says `role = entities` is attached
  apart from the concept stores (as a dictionary pack is), and read only by
  the entity queries: a name to things (most popular first), a thing's
  claims and literals, its name in a language. "alien" stays a word.
- **The snapshot** is three TSV files from QLever, one plain query per
  question, no aggregation. Wikidata now keeps a name common to every
  language once, as `mul`, and drops the `es`/`en` copies: the export maps
  `mul` to both languages where a language has none, without which most
  people had no name.
- **The builder** (`talos-pack works`) writes a pack source and builds it
  with the hand-written-source builder; 32 707 concepts, 27.4 MB.
- **Answers** name the work and its year; an unknown title, or no entities
  pack, is said (unhandled, intent kept), as `define` does without a
  dictionary. Asking "which one?" on close ties is not in this cut.
- **Battery**: 12 rows per language, written before the manifest: 12/12 in
  both, by rules alone too.

## Implementation notes (every kind, 2026-12-01)

- **One pack, `entities`**, built by `talos-pack entities` from
  `export-entities.py`'s snapshot: every kind of the spike, 120 993
  selected items and 30 000 more named only. `talos-pack works` is gone.
- **Five more intents**: `entities.place`, `entities.figure`,
  `entities.life`, `entities.country`, `entities.element`, answered by one
  handler from a table of properties (predicate, shape of the value,
  reply). Figures and lives sit at priority 61, above `calc.convert` and
  `clock.date`, which took "how many people live in X" and "date of birth
  of X".
- **Names**: a spelling both languages share is kept once, names before
  other names (the English name is never lost to a Spanish alias); a
  person also gets their family name; at most three other names. A name
  reads in `lang`, else the other language's name, else another name.
- **Values**: counts and quantities from the best-ranked statement,
  normalised to SI; years from Wikidata's RDF, which numbers them as
  astronomers do (-0383 is 384 BC); one date per item, the earliest.
- **Size**: 127 MB, over the 60 MB budget at the time; the owner raised
  it to 150 MB (amendment below). Measured: 560 000 claims (49 MB
  with their two indexes) and 350 000 lexemes (60 MB with forms, senses
  and indexes); the spike's 57 MB was a two-table stand-in with integer
  ids. Memory is unchanged (a 256 KB page cache). Ways back under the
  budget, for the owner: fewer municipalities outside Spain and no
  municipal area or elevation (about -35 MB), or a compact schema for
  entities packs (integer ids, no reverse index), which would be a new
  decision.
- **Battery**: 58 rows per language for the new intents, written before
  the manifest: 58/58 in both. "Who is / was X" stays `wikipedia.about`
  (golden turns).

## Amendment: budget 150 MB (2026-12-01)

Measured with the pack attached, one process answering fourteen varied
questions (macOS, mean of three runs): peak resident memory 10.5 MB with
no pack, 11.6 MB with the entities pack, 12.0 MB with the vocabulary,
dictionary and entities packs. A pack costs disk, not memory. The owner
accepted the 127 MB pack for the general knowledge it gives and set the
budget at 150 MB; the compact schema and the cuts above stay noted, not
planned. A cold read from an SD card on the board is still to be measured
(ROADMAP v1.0).

## Amendment: "which one?", inverse questions, comparisons (v0.8, 2026-12-12)

- **"Which one?"** replaces "the most linked, and say which" when the two
  most linked readings of the right kind are close: within a **factor of
  10** of each other's popularity rank (not three as first written: ten is
  the bound "did you mean?" already uses, and ranks in the pack are
  positions, not link counts, so three asked almost never). Only when the
  two can be told apart (year, country or containing place, year of
  birth); at most two options; answered by that, the full name or the
  position. Asked by `entities.work` and the fact intents.
- **Inverse questions** read `claim_reverse` (object, predicate), as
  `entities.works` does; the element of a symbol or atomic number scans the
  claims of one predicate (no index on literals, about 30 ms). Answers list
  at most 8 things, then how many more.
- **Comparisons** read one figure of two things; no new data.
- No schema or pack change.

## Amendment: one answer for all (v0.9, 2026-12-15)

- **"Which one?" is not asked when it would not change the answer.** On
  0.8.1, «¿quién dirigió El Señor de los Anillos?» asked between two of
  Peter Jackson's three films. Before asking, every thing within the
  factor of 10 is answered. If all the answers are the same (the same
  people, or the same values, compared by id), the answer is given at once
  and names the set of works.
- **Only two options remain** when the answers differ. Measured on the
  pack: *las dos torres* (`wd:Q164963`) holds the name; it was left out by
  this rule, not by the data.
- No schema or pack change.

## Amendment: "who is" without Wikipedia (v0.9, 2026-12-15)

- **The decision said "who is" is never this pack's.** That still holds
  while Wikipedia answers. When it cannot (no network, unreachable, no
  article), `wikipedia` answers from the pack instead of saying it cannot.
  The answer is a record of the facts the pack holds, built from a
  template, marked with the fallback `entities`. Offline this replaces
  «No tengo acceso a la red» for the things the pack knows.
- **No gendered sentence.** Without gender (`P21`) or demonyms, a Spanish
  sentence like «es un director británico» would be wrong for many
  people. The record lists labelled facts instead. Adding gender would
  mean rebuilding the pack, which is left for a later decision.
- What a thing is comes from the facts it has: the pack's `instance_of`
  claims are not built from the snapshot.
- No schema or pack change.

## Amendment: chained questions (v0.9, 2026-12-15)

A subject may describe a thing through a link («la capital de Francia»,
"the director of Alien", «el país donde nació Shakira»). The skill
follows at most two links over facts it already reads, taking the most
popular thing that has the link and its first value, without asking
"which one?", and says each link before the answer so the reading is
visible. The full name is tried first, so a title held whole is never
split. Nothing new is stored: the links are the pack's own claims, and
no classifier example changed (the subject slot already takes any
phrase).

## Amendment: lists and superlatives (v0.9, 2026-12-15)

`entities.list` and `entities.rank` read the stored places backwards.
The pack keeps no class for its things, so a kind (country, river,
island, city, division) is read from the facts a thing has; for cities
that reading needs a density floor and a few name words to keep out
regions and metropolitan areas, and stays loose in lists. A rebuild with
a class claim would make it exact; it is not needed for the answers
v0.9 gives. A superlative starts from the figure and checks kind and
scope thing by thing (one scan of the figure, about 50 ms), since
reading every place of a continent took up to a second. Only the
countries of a continent are counted: nothing else is held as a closed
set.

Follow-ups over lists and rankings («¿y en Asia?», «¿y el segundo?»)
keep the question asked in the remembered thing's `property`, as text,
instead of a new field in the engine's `Entity`: the engine stores it and
never reads it, and the conversation memory stays one shape. «¿y en …?»
is matched below `timezones` and `translate`, and taken only after a list
or a ranking.

## Alternatives considered

- **Query Wikidata at run time** (like `wikipedia`). Always fresh, no disk;
  but needs the network and a stable service, which is exactly the
  dependency this decision avoids.
- **Build from the full JSON dump.** Complete and exact, no third-party
  endpoint; but more than 100 GB to stream for every build. Kept as the
  fallback.
- **Ship the data in the binary.** Rejected for anything of this size
  (ADR 0006); refreshing would mean a release.
- **A separate store or format** (a key-value file, a custom index). The
  knowledge schema already has entities, names ranked by sense and dated
  claims; a second store would duplicate the query layer.
- **Everything in Wikidata above a low threshold.** Millions of entities,
  hundreds of megabytes, more ambiguous names; the popular tail answers the
  questions people actually ask. The threshold can be lowered later with
  the same builder.
- **One intent per property.** Sixteen small intents would weaken the
  classifier (few examples each, many near neighbours); grouping by question
  family keeps classes distinct and the property in a rule's fixed slot.

## Amendment: indexes for rankings (v0.9, 2026-12-16)

A superlative over places ("the largest island", «la ciudad más poblada
de España») read every claim of its figure: the pack had no index by
predicate, so 90–120 ms a question and up to 28 MB of memory on a laptop,
over the plan's 50 ms. Packs are now built with two more indexes,
`claim_predicate (predicate, subject)` and `claim_figure (predicate,
CAST(literal AS REAL), subject)` over live claims (KNOWLEDGE.md §2): a
ranking reads the top of its figure a few hundred rows at a time, and in
a country or a division only the things the reverse index says it holds
are checked. Measured: every ranking 2–18 ms, peak memory 15–17 MB. The
pack grows from 127 to 146.5 MB, within the 150 MB budget; the owner
chose rebuilding it. A pack built before still answers, by a scan.

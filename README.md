# Talos

A deterministic assistant that answers without a language model.

Talos understands a bounded set of requests, answers them the same way every
time, and says so when a message is outside what it knows. It is built to run
on small hardware: one static binary of a few megabytes, optional SQLite
knowledge packs, and about 12 MB of memory.

> **Status: early, working.** Fourteen skills, a command line and an
> OpenAI-compatible server run today, in Spanish and English. With its
> knowledge packs it defines and translates words and answers factual
> questions about films, books, places, people, languages and chemical
> elements, offline. Recognition is at 93 % (Spanish) and 91 % (English) on
> its evaluation batteries. See [Where it stands](#where-it-stands).

## What it does today

| Skill | Ask it | Shortcut |
|---|---|---|
| `clock` | "qué hora es", "what day is it", "cuánto falta para navidad" | `/hora` `/time`, `/fecha` `/date` |
| `timezones` | "qué hora es en Tokio", "time difference between Madrid and Lima" | `/horaen` `/timein` |
| `calc` | "cuánto es 12 por 12", "15% of 80", "100 km/h a millas por hora", "100 dólares en euros" | `/calc` |
| `random` | "tira dos dados de 8 caras", "flip a coin", "elige entre pizza y sushi" | `/dado` `/roll`, `/moneda` `/coin` |
| `define` | "qué significa guitarra", "what does bank mean" | `/definir` `/define` |
| `relations` | "¿la ballena es un mamífero?", "tipos de árbol", "parts of a flower", "¿la mano tiene dedos?", "sinónimos de rápido", "opposite of generous" | `/tipos` `/kinds`, `/partes` `/parts`, `/sinonimos` `/synonyms`, `/antonimos` `/antonyms` |
| `translate` | "cómo se dice perro en inglés", "translate good morning to Spanish" | `/traduce` `/translate` |
| `entities` | "quién dirigió Interstellar", "capital de Australia", "¿cuántos habitantes tiene Lyon?", "when was Frida Kahlo born?", "símbolo del oro", "¿cuántos años tenía Cervantes al morir?", "¿cuántos habitantes tiene la capital de Francia?", "el río más largo de Asia", "¿y el segundo?", "list the countries in Africa" | |
| `wikipedia` | "háblame de Valencia", "quién fue Ramón y Cajal", "tell me about Lisbon" | `/wiki` |
| `teach` | "cuando digo peli quiero decir dime un refrán" | |
| `preferences` | "me llamo Ana", "I live in Lisbon", "olvida mi nombre" | |
| `lists` | "apunta leche y pan en la lista de la compra", "what's on my shopping list?", "vacía la lista" | |
| `notes` | "toma nota: llamar al fontanero", "read my notes", "borra la nota 2" | |
| `fortune` | "dime un refrán", "tell me a saying" | `/refran` `/fortune` |
| `help`, `identity`, `smalltalk` | "qué sabes hacer", "who are you", "hola" | `/ayuda` `/help` |

`define`, `relations`, `translate` and `entities` answer from knowledge packs, installed
apart from the binary ([below](#knowledge-packs)); without them they say what
is missing. `wikipedia` needs the network.

When a request lacks something, Talos asks for it ("¿Para cuándo?") and takes
the next message as the answer. A request it is not sure of is confirmed
first ("¿Te refieres a…?"), and a change it guessed (a name, a city) is
asked about before it is stored. When nothing matches, a small ELIZA-style
reflector hands the conversation back: it recognises the shape of a sentence
(an opinion, a plan, a complaint), avoids repeating itself, and brings back
something you mentioned earlier ("Volviendo a tu perro: ¿qué más?"); the
outcome says the message was not handled.

### Unit conversion

`calc` converts between units of the same kind, with exact factors (shown
exactly when the conversion is exact, rounded with `≈` otherwise):

- **Length, mass, volume, time, speed**: mm to miles, g to pounds, ml to US
  gallons, seconds to years, m/s, km/h, mph, knots.
- **Temperature**: °C, °F, K; a bare "grados" is read from the other unit,
  or asked.
- **Data size**: bytes to TB, with the binary sizes (GiB) named alongside.
- **Area**: cm² to mi², hectares, acres.
- **Energy**: J, kJ, cal, kcal, Wh, kWh, BTU.
- **Pressure**: Pa, hPa, bar, atm, psi, mmHg.
- **Power**: W, kW, hp, CV.
- **Angles**: degrees, radians, gradians, arc minutes and seconds, turns.
- **Force**: N, kN, dyn, kgf, lbf ("10 newton a kg" reads kg as kgf).
- **Fuel economy**: l/100 km, km/l and US mpg (l/100 km is the inverse).
- **Kitchen**: US cups, pints and quarts, tablespoons, teaspoons.

Units are typed as symbols or names in either language, up to three words
("millas por hora", "pounds per square inch"). With no target unit, Talos
uses the remembered metric or imperial preference ("convierte 10 millas" →
km), or asks. Frequency and data rates are not supported; it says so.

**Currencies**: "100 dólares en euros", "1000 yen in pounds". The euro and the
currencies the European Central Bank publishes, at its daily reference rates:
approximate, dated, never what a bank charges. With `--net`, Talos downloads
the rates when a newer publication is due (about 16:00 CET on working days)
and keeps them in `user.db`; otherwise it uses the stored ones, says when
they may be out of date, and says why when it has none. "$" and "dólar" are
the US dollar; a bare "peso" is asked about.

### What it answers about the world, and what not

With the entities pack, Talos answers questions that name what they ask for:

- **Works**: who directed a film, who wrote a book ("Interstellar (2014) es
  una película de Christopher Nolan"), and the other way round, the films or
  books of a person («¿qué libros escribió Isaac Asimov?»).
- **Places**: capital, country, region, continent, where a river flows,
  which sea an island is in.
- **Figures**: population, area, elevation, a river's length, a language's
  speakers. Changing figures are dated ("según Wikidata (2026)").
- **People**: when and where they were born or died, nationality,
  occupation.
- **Countries**: currency and official languages.
- **Chemical elements**: symbol and atomic number.
- **Works of a person**: the films a director made or the books an author
  wrote («¿qué películas dirigió Nolan?»).
- **The other way round**: the countries that use a currency or speak a
  language, the rivers that flow into a sea or river, the element of a
  symbol or an atomic number («¿qué países usan el euro?», "what is element
  26?"); at most eight, then how many more.
- **Comparisons** of two things: population, area, elevation, a river's
  length, who was born first («¿qué tiene más habitantes, Madrid o
  Barcelona?», "who is older, Picasso or Dalí?"), both values given.
- **Which one?** When two things of a name are about as popular, Talos asks
  («¿Te refieres a «Córdoba» (Argentina) o a «Córdoba» (España)?») and «la
  de España» or «la primera» answers.

**Follow-ups** keep the subject of the last answer for three turns:
«¿cuál es la capital de Australia?» «¿y cuántos habitantes tiene?», «¿y de
Francia?», "when was she born?", "who directed it?". The subject lives in
the conversation's memory only; an edited earlier message starts afresh.

A misspelt name gets a suggestion, never a guessed answer: «No sé quién
dirigió «Interestellar». ¿Quizá quisiste decir «Interstellar»?»; "sí" answers
it.

It does not answer:

- **"Who is / was X?"** That is Wikipedia's, with the network; offline Talos
  says it cannot look it up.
- **Anything after the snapshot** (2026-12-01), plots, casts, ratings,
  office holders (presidents, mayors), sports results, prices.
- **Comparisons of more than two things**, by how much, or heights of
  people and buildings. Questions about words and kinds of things ("is a
  whale a mammal?") are `relations`'.
- **When one of two things of a name is far more popular**, it answers,
  and the reply names its year or country.

## What it is

- **Deterministic.** Same input, same state and same clock give the same
  answer, byte for byte. No sampling, no model in the answer path.
- **Light.** A 5.1 MB binary; about 12 MB of memory; a turn in microseconds to
  about a millisecond.
- **Bilingual.** Spanish and English, each written natively.
- **Standalone.** Every skill is built in. Nothing else has to be running,
  and nothing leaves the machine unless the network is allowed (`--net`),
  which only `wikipedia` and `summarize` use. Other tools (weather, search…)
  can be plugged in at run time as external MCP skills, outside the binary
  ([docs/EXTERNAL_SKILLS.md](docs/EXTERNAL_SKILLS.md)).
- **Honest.** Every answer carries a status — `answered`, `deflected` or
  `unhandled` — so a host can pass the turn on to something else.

## What it is not

- Not a language model, and not a wrapper around one. It does not write or
  translate free text, and it does not hold an open conversation: its small
  talk keeps a chat going without understanding it. It does summarise —
  extractively: the source's own sentences, chosen from text you paste, a
  page you point it at, or a Wikipedia article, never rephrased and never
  from memory.
- Not an alarm clock: no timers or reminders (Talos never speaks first).
- Not a companion: no mood tracking, no personality engine, no unsolicited
  messages.
- Not multi-tenant: one owner, many conversations.

## Build and run

Needs a Rust toolchain; the version is pinned in `rust-toolchain.toml`.

```sh
cargo build --release -p talos
./target/release/talos chat                # a conversation at the terminal
./target/release/talos ask "qué hora es"   # one question
./target/release/talos explain "hola"      # how a message is answered, stage by stage
./target/release/talos serve --port 8765   # the server
./target/release/talos --net chat          # with the network: Wikipedia and page summaries
```

The server speaks the OpenAI chat-completions interface, so an existing chat
client can use it with the model name `talos`:

```sh
curl -s localhost:8765/v1/chat/completions \
  -d '{"model":"talos","messages":[{"role":"user","content":"cuánto es 12 por 12"}]}'
```

Each reply carries a `talos` object and an `X-Talos-Status` header with the
status and the recognised intent. The server listens on loopback by default
and refuses any other address without a token (`--token` or `TALOS_TOKEN`).
Details in [docs/API.md](docs/API.md).

### Data

Talos keeps what it remembers in `user.db` under its data directory:
`$TALOS_DATA_DIR`, else `$XDG_DATA_HOME/talos`, else `~/.local/share/talos`.
Knowledge packs are `*.talospack` files in `packs/` inside it.

## Knowledge packs

Packs are SQLite files installed apart from the binary, in `packs/` under the
data directory. None is in the repository; each is built from its sources by
`talos-pack`, and each carries its sources' licences in a `.NOTICE` file. A
pack costs disk, not memory: Talos reads it page by page with a 256 KB cache.

| Pack | For | Size | Licence |
|---|---|---|---|
| `vocabulary` | `define`, `relations`, `translate` | 78 MB | CC BY 4.0, CC BY 3.0, WordNet, CC0 |
| `dictionary-es` (optional) | better Spanish definitions | 80 MB | the dictionary's own |
| `entities` | `entities` | 146 MB | CC0 (Wikidata) |
| `lexicon` | `translate` fallback | 15 MB | CC BY-SA 3.0 (WikDict/Wiktionary) |

Measured peak memory of a process answering a mixed conversation: 12 MB with
no pack, 16.5 MB with all three (20 MB when it ranks places).

### The vocabulary pack

`define` and `translate` need a vocabulary pack, which is not in this
repository. It is built from four downloaded inputs (Open English WordNet,
the Spanish wordnet of the Multilingual Central Repository and the two CILI
maps that join them to each other and to Wikidata) and a fifth that is in the
repository: a CC0 snapshot of Wikidata's Spanish descriptions
(`knowledge/sources/`), which give a Spanish gloss to words the Spanish
wordnet has none for. Where to get the four files and their checksums is in
[docs/DEVELOPMENT.md](docs/DEVELOPMENT.md) and
[docs/research/wordnet-sources.md](docs/research/wordnet-sources.md).

```sh
cargo run --release -p talos-pack -- wordnet DIR    # DIR holds the four downloaded files
mkdir -p ~/.local/share/talos/packs
cp target/packs/vocabulary.talospack ~/.local/share/talos/packs/
./target/release/talos packs list
```

The pack holds about 120,000 concepts, 162,000 English and 94,000 Spanish
words, in 78 MB. It carries its sources' licences, which are not this
project's: see the `vocabulary.NOTICE` written beside it. Concepts whose
definition calls them a slur or an obscenity are left out, so that no
translation offers one.

`define` answers better from a real dictionary. Talos ships none, but it
converts one in the format e-readers use (Kobo's `dicthtml`) into a pack:

```sh
cargo run --release -p talos-pack -- kobo dicthtml-es-es.zip \
  --lang es --name Wikcionario --license "CC BY-SA 4.0"
cp target/packs/dictionary-es.talospack ~/.local/share/talos/packs/
```

With one installed, "qué significa fui" answers with the entry for "ir":
its part of speech, its first definitions and the dictionary's name. The
dictionary is yours to choose, and its licence is its own. Details in
[docs/KNOWLEDGE.md](docs/KNOWLEDGE.md#dictionary-packs).

### The lexicon pack

A plain bilingual word-pair lexicon, Spanish–English and English–Spanish,
built from [WikDict](https://www.wikdict.com/page/download)'s SQLite
databases (Wiktionary through DBnary, CC BY-SA). It holds no concepts:
`translate` reads it only after the concept store, as a fallback, and says
so. Download `es-en.sqlite3` and `en-es.sqlite3` into one directory, then:

```sh
cargo run --release -p talos-pack -- lexicon DIR
cp target/packs/lexicon.talospack ~/.local/share/talos/packs/
```

The 2026-11 snapshot gives about 88,000 Spanish and 76,000 English words,
222,000 pairs in 15 MB, built in about 2 s. Markup and over-long entries
are dropped, duplicates folded, and each word keeps at most five
candidates in the source's order.

### The entities pack

Built from a Wikidata snapshot (CC0) taken with a script in the repository:
about 121,000 popular films, books, countries, cities, regions,
municipalities (every one in Spain), people, languages, rivers, islands and
chemical elements, named in Spanish and English
([ADR 0019](docs/adr/0019-entities-pack.md)).

The [v0.9.0 release](https://github.com/pixelotes/talos/releases/tag/v0.9.0)
carries a built one (`entities.talospack.zst`, 37 MB; `entities.sha256` is the
checksum of the compressed file):

```sh
mkdir -p ~/.local/share/talos/packs
zstd -d entities.talospack.zst -o ~/.local/share/talos/packs/entities.talospack
cp entities.NOTICE ~/.local/share/talos/packs/
```

Or build it yourself:

```sh
python3 -I knowledge/sources/export-entities.py DIR     # the snapshot, ~4 min
cargo run --release -p talos-pack -- entities DIR       # → target/packs/entities.talospack
cp target/packs/entities.talospack ~/.local/share/talos/packs/
```

Building needs several GB of memory; the pack does not. The snapshot's date
and checksums are in [knowledge/sources/README.md](knowledge/sources/README.md).

## Where it stands

Measured on the development machine; the figures and how they were taken are
in [evals/BASELINE.md](evals/BASELINE.md) and
[docs/DEVELOPMENT.md](docs/DEVELOPMENT.md).

| | Now | Target |
|---|---|---|
| Intents recognised, on the evaluation batteries (543 phrases each, mean of 5 trainings) | 94.3 % (es), 92.8 % (en) | 93 %, 95 % |
| Wrongly accepted, of 113 messages that should not be | 2 (es), 2 (en) | at most 3 |
| Small talk ending in "I didn't understand that" (90 turns) | 23 % (es), 20 % (en) | 15 % |
| Binary | 5.4 MB (4.5 MB without the network client) | 6 MB |
| Memory, a mixed conversation with every pack attached | about 16.5 MB; 20 MB with rankings of places | 20 MB |
| A dictionary lookup, p99 | 1.3 ms | 10 ms |
| A ranking of places ("the largest island"), worst seen | 18 ms | 50 ms |

The batteries are small: retraining alone moves them by about a point, so
compare changes by the mean of several seeds ([docs/MODEL.md](docs/MODEL.md)).

Known to be rough:

- **Spanish in the vocabulary pack.** Half of its Spanish concepts have no
  Spanish definition, the Spanish source does not order senses, and
  irregular Spanish verb forms are not found. A dictionary pack (above)
  answers `define` instead and has none of the three problems; translation
  still reads the vocabulary pack.
- **English recognition** is behind Spanish and short of its target; long
  and indirect requests are the hardest for both.
- **Recognition of `define` and `teach`** is the weakest.
- **Entities**: names shared by several things are answered by popularity,
  not asked about; figures age with the snapshot; the pack's names follow
  Wikidata's labels, so some come out long ("Alien, el octavo pasajero").
- **Wikipedia's limits.** A dozen requests in a few minutes got 429 for
  a while; questions asked at a person's pace pass. Its policy asks
  automated clients to name a contact: set `TALOS_CONTACT`. Not yet tried
  from a cloud server.
- **Platforms.** Developed on macOS; the Linux builds are produced by CI and
  have had little use.

Next: version 1.0, measured on a Raspberry Pi (memory, latency, a cold read
from an SD card) and released for small hardware. The plan is in
[docs/ROADMAP.md](docs/ROADMAP.md).

## Documentation

| Document | What it covers |
|---|---|
| [docs/DESIGN.md](docs/DESIGN.md) | Architecture: the turn pipeline, components, budgets |
| [docs/SKILLS.md](docs/SKILLS.md) | Skills, manifests, slots, the reflector |
| [docs/SKILL_AUTHORING.md](docs/SKILL_AUTHORING.md) | Writing a skill, step by step |
| [docs/EXTERNAL_SKILLS.md](docs/EXTERNAL_SKILLS.md) | Connecting external MCP skills (e.g. Dédalo) at run time |
| [docs/KNOWLEDGE.md](docs/KNOWLEDGE.md) | The knowledge store: schema, packs |
| [docs/MODEL.md](docs/MODEL.md) | The intent classifier and its file format |
| [docs/API.md](docs/API.md) | Command line and HTTP interfaces |
| [docs/DEVELOPMENT.md](docs/DEVELOPMENT.md) | Building, testing, measuring; decisions taken along the way |
| [docs/ROADMAP.md](docs/ROADMAP.md) | Milestones and exit criteria |
| [docs/adr/](docs/adr/README.md) | Architecture decision records |

## Origin

Talos is a from-scratch redesign of the idea behind an earlier component of the
same name inside the Tomos project. It shares the concept and none of the code.
See [ADR 0002](docs/adr/0002-clean-room-rewrite.md).

## Licence

[MIT](LICENSE). Knowledge packs built from third-party sources carry their own
licences. See [ADR 0014](docs/adr/0014-mit-licence.md).

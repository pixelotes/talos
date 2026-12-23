# Entities: facts about named things

Questions about a named thing — a film, a book — answered from an entities
pack ([ADR 0019](../adr/0019-entities-pack.md)): a Wikidata snapshot, built
offline, attached apart from the dictionary packs so that a title is never a
sense of a word. Without an entities pack the skill has nothing to answer
from and says so («No tengo datos de lugares, personas ni obras…»), unhandled with
the intent kept, as `define` does without a dictionary.

The pack holds films and literary works, countries, cities, first- and
second-level divisions, municipalities, people, chemical elements,
languages, rivers and islands (ADR 0019, amendment). Each family of
question is its own intent: `entities.work` and its inverse
`entities.works`, `entities.place`,
`entities.figure`, `entities.life`, `entities.country`, `entities.element`,
and from v0.8 `entities.inverse` (the countries that use a currency, the
element of a symbol…) and `entities.compare` (one figure of two things),
and from v0.9 `entities.list` and `entities.rank` (lists and superlatives).

## Behaviour shared by the skill

- **A name to a thing.** The title is looked up as typed, in either
  language, as a title or another name (an alias, or the title before its
  subtitle: "Alien" for *Alien, el octavo pasajero*). Case, accents and
  punctuation do not matter.
- **The kind decides.** A question about a director reads only things that
  have a director; one about an author, only things that have an author.
  "¿Quién escribió Drácula?" is the novel even where a film of that name is
  more popular.
- **The most popular reading, or "which one?"** (v0.8). When several
  things of the right kind share the name, the most linked one in
  Wikipedia is answered, and the reply gives its year or its country, so
  that the user can tell which it is; unless the second is about as
  popular (its rank within a factor of 10 of the first's, the bound "did
  you mean?" uses) and the two can be told apart by what tells such things
  apart (a work's year, a place's country or the place it is in, a person's
  year of birth). Then Talos asks, with at most two options: «¿Te refieres
  a «Córdoba» (Argentina) o a «Córdoba» (España)?» / "Do you mean Córdoba
  (Argentina) or Córdoba (Spain)?". The answer may be what tells it apart
  («la de 1984», "Argentina"), the full name when the names differ, or the
  place («la primera», "the second one"); «ninguna» / "neither" lets it go.
  The chosen thing is answered as if named alone. `entities.work` and the
  facts ask; `entities.works`, inverse questions and comparisons take the
  most popular (ADR 0019, amendment of v0.8).
- **One answer for all, no question** (v0.9). When every thing that
  "which one?" would choose among gives the same answer to what was asked,
  Talos answers instead of asking. "Every thing" means all those within the
  factor of 10, not only the two it would offer. For a work, the reply names
  the set: «Las películas llamadas «El Señor de los Anillos» de 2001,
  2002 y 2003 son de Peter Jackson.» / "The films called The Lord of the
  Rings from 2001, 2002 and 2003 were directed by Peter Jackson." For a
  fact, it answers as for the most popular (the same value either way).
  Answers are compared by the things and values the pack holds, not by
  their names. When they differ, Talos asks as above, between the first
  two.
- **Unknown, said.** A name the pack does not hold, or holds only as
  something without what was asked, gets «No sé quién dirigió «X».» /
  "I don't know who wrote X." (unhandled, intent kept); nothing is
  guessed.
- **Did you mean?** After a miss, a close name the pack holds is offered
  as a question, never answered unasked: «No sé quién dirigió
  «Interestellar». ¿Quizá quisiste decir «Interstellar»?». Close is a
  bounded edit distance (insertions, deletions, substitutions, swaps of two
  neighbours) over the name as keyed: none for names of up to 3 letters,
  one up to 7, two beyond. Only things that have what was asked count (a
  film for "who directed"). The closest names win, then the most popular,
  then a main name over another name; the name is offered as written in the
  pack («Luis Gómez», an alias of Luis Guzmán). One name asks yes or no;
  a second is offered beside it ("¿«Alien» o «Aliens»?") only when it is
  about as popular (rank within a factor of 10); never more than two. Yes,
  or the chosen name, asks the question again with it, and offers nothing
  a second time; no or "ninguna" leaves it unknown. The search scans every
  name of the pack, only on a miss (about 40 ms on a laptop).
- **Source.** The data is Wikidata's (CC0). A figure that changes
  (population, speakers) is answered with the snapshot's year («según
  Wikidata (2026)»); one that does not (a director, a birth date) carries no
  date.
- **The property decides too.** Every intent's question names what it asks
  for; only things that have it are read («¿cuántos habitantes tiene
  Córdoba?» reads places with a population). A place shared by several
  answers the most popular, and names its country when the answer is a
  figure, so that the user can tell which it is.
- **Numbers** are written as the conversation's language writes them
  (14.264.798 / 14,264,798), areas in km², lengths in km, elevations in m,
  rounded to what makes sense.
- **Dates**: a full date when Wikidata has one; only the year when the day
  is 1 January (Wikidata's way of storing a year alone); «a. C.» / "BC"
  before year 1.

## entities.work

**Recognises** — who directed a film or wrote a book: «¿quién dirigió X?»,
«¿quién es / fue el director de X?», «¿quién escribió X?», «¿quién es el
autor / la autora de X?», «autor de X», «director de X», also as indirect
requests («¿sabes quién dirigió X?», «dime quién escribió X»). English: "who
directed X?", "who's the director of X?", "who wrote X?", "who is the author
of X?", "author of X", "director of X", "do you know who directed X?".

**Slots**
- `work` — `term`, required: the title as typed.
- `property` — `choice` (`director` | `author`), internal, set by the
  pattern.

**Answers** — the work's title in the conversation's language (the other
language's when it has none), its year when known, and the people:

```text
[es] U: ¿quién dirigió Interstellar?
     T: Interstellar (2014) es una película de Christopher Nolan.   → answered · entities.work · work=Interstellar
[en] U: who wrote Cien años de soledad
     T: One Hundred Years of Solitude (1967) was written by Gabriel García Márquez.
[es] U: quién dirigió Matrix
     T: The Matrix (1999) es una película de Lana Wachowski y Lilly Wachowski.
[es] U: quién escribió Interstellar
     T: No sé quién escribió «Interstellar».   → unhandled · entities.work
[es] U: ¿quién dirigió Interestellar?
     T: No sé quién dirigió «Interestellar». ¿Quizá quisiste decir «Interstellar»?
                                                → asks · entities.work
[es] U: sí
     T: Interstellar (2014) es una película de Christopher Nolan.
```

**Does not**
- «¿quién es / fue / era X?», "who is / was X" → `wikipedia.about`, always,
  even when X is in the pack (a director, an author, a character): this
  skill answers only questions that name what they ask for (director,
  author, and later birth, capital…), never "who is". From v0.9 the
  pack answers "who is" only through `wikipedia`, when Wikipedia cannot
  (below, "Without Wikipedia").
- «¿de qué trata X?», plots, casts, ratings: not held; unhandled.
- «¿qué películas dirigió X?» (the inverse): `entities.works`, below.
- A title the pack does not hold: said to be unknown (see above), never
  guessed.

## entities.works

**Recognises** — the films or books of a person, the inverse of
`entities.work`: «¿qué libros / novelas / obras escribió X?», «¿qué ha
escrito X?», «¿qué películas dirigió / ha dirigido X?», «¿qué dirigió X?»,
«libros escritos por X», «películas dirigidas por X», «bibliografía /
filmografía de X», «libros de X», «películas de X». English: "what books
did X write?", "what has X written?", "which films did X direct?", "books
by X", "films directed by X", "X's books", "X's films", "bibliography /
filmography of X".

**Slots**
- `person` — `term`, required: the person as typed.
- `property` — `choice` (`director` | `author`), internal, set by the
  pattern.
- `loose` — internal, set by the patterns that also read a topic
  («libros de X», «películas de X»).

**Answers** — the five most popular of the person's works, in the order
they came out (a work without a year last), each with its year; «Algunas
películas de X: …» / "Some films by X: …" when the pack holds more than
five, «X dirigió …» / "X directed …" when it holds no more. Titles are
quoted (a title may hold a comma: «Yo, Robot»), without the note Wikidata
adds to tell one apart ("(obra de teatro)"). The person is named as the
pack names them ("Cervantes" → Miguel de Cervantes).

```text
[es] U: ¿qué películas dirigió Christopher Nolan?
     T: Algunas películas de Christopher Nolan: «Batman Begins» (2005),
        «The Dark Knight» (2008), «Inception» (2010), «Interstellar» (2014)
        y «Oppenheimer» (2023).          → answered · entities.works · person=Christopher Nolan
[en] U: what did Miguel de Cervantes write?
     T: Miguel de Cervantes wrote "Don Quixote" (1605), "Exemplary Novels"
        (1613) and "Galatea".
[es] U: qué libros ha escrito Christopher Nolan
     T: No sé qué escribió «Christopher Nolan».   → unhandled · entities.works
```

- **The kind asked decides**, as in `entities.work`: books for «escribió»,
  films for «dirigió». A classifier's guess («¿qué obras hizo
  Kubrick?») has no kind: the one the person has more of answers, books on
  a tie.
- **Did you mean?**, as in the rest of the skill: «No sé qué películas
  dirigió «Cristopher Nolan». ¿Quizá quisiste decir «Christopher
  Nolan»?».
- **A topic is not a person.** «películas de miedo», «libros de cocina»:
  when a loose pattern («libros de X») reads a name the pack does not hold
  and has nothing close to offer, the skill declines and the turn goes on
  as if no rule had matched (no «No sé qué películas dirigió «miedo»»).
- **"What did you write?"** is not about a person: declined.

**Does not**
- List every work, or count them: the pack holds the most linked works
  only, so neither "all" nor a number would be true.
- Read roles other than director and author (actor, composer, producer).

## entities.place

**Recognises** — where a place is: «¿cuál es la capital de X?», «capital de
X», «¿en qué país está X?», «¿de qué país es X?», «¿en qué provincia /
región / comunidad / estado está X?», «¿en qué continente está X?», «¿dónde
desemboca X?», «¿en qué mar está X?». English: "what's the capital of X?",
"which country is X in?", "which state / region / province is X in?", "what
continent is X on?", "where does X flow into?", "which sea is X in?".

**Slots** — `subject` (`term`, required); `property` (internal: `capital`,
`country`, `located_in`, `continent`, `mouth`, `body_of_water`).

```text
[es] U: ¿cuál es la capital de Australia?
     T: La capital de Australia es Canberra.
[es] U: ¿dónde desemboca el Ebro?
     T: El río Ebro desemboca en el mar Mediterráneo.
[en] U: which country is Porto in?
     T: Porto is in Portugal.
```

## entities.figure

**Recognises** — a figure of a place or a language: «¿cuántos habitantes
tiene X?», «población de X», «¿qué superficie tiene X?», «¿a qué altitud
está X?», «¿cuánto mide / qué longitud tiene X?» (a river), «¿cuántos
hablantes tiene X?». English: "how many people live in X?", "population of
X", "what's the area of X?", "how high is X above sea level?", "how long is
X?", "how many speakers does X have?".

**Slots** — `subject`; `property` (internal: `population`, `area`,
`elevation`, `length`, `speakers`, and from v0.9 `density`).

```text
[es] U: ¿cuántos habitantes tiene Lyon?
     T: Lyon (Francia) tiene 519.127 habitantes, según Wikidata (2026).
[en] U: how long is the Nile?
     T: The Nile is 6,650 km long.
```

**Density (v0.9)** — «¿qué densidad de población tiene X?», «densidad de
(población de) X», «¿cuál es la densidad de X?»; "population density of
X", "what's the density of X?", "how densely populated is X?". Computed:
the population over the area, in inhabitants per km², whole from 10 up,
one decimal below. A place without both is «No tengo ese dato». Dated by
the snapshot, as the population is; the country is named as for the
population.

```text
[es] U: ¿qué densidad de población tiene Lyon?
     T: Lyon (Francia) tiene una densidad de 10.845 hab./km², según Wikidata (2026).
[en] U: population density of Australia
     T: Australia has a population density of 3.6 inhabitants per km², according to Wikidata (2026).
```

**Does not** — "how tall is" a person or a building, heights of mountains
(not held yet).

## entities.life

**Recognises** — «¿cuándo nació X?», «¿en qué año nació X?», «¿dónde nació
X?», «¿cuándo / dónde murió X?», «¿de qué nacionalidad era X?», «¿a qué se
dedicaba X?», «fecha / lugar de nacimiento de X». English: "when was X
born?", "where was X born?", "when / where did X die?", "what nationality
was X?", "what did X do (for a living)?".

**Slots** — `subject`; `property` (internal: `born_on`, `born_in`,
`died_on`, `died_in`, `nationality`, `occupation`).

```text
[es] U: ¿cuándo nació Frida Kahlo?
     T: Frida Kahlo nació el 6 de julio de 1907.
[en] U: where did Napoleon die?
     T: Napoleon died in Longwood.
```

**Does not** — «¿quién fue X?» → `wikipedia.about` (above). A death date
the pack lacks is said to be unknown, never read as "alive".

**Age (v0.9)** — `property = age`, computed from the dates the pack holds
and the turn's date (the injected clock: deterministic):

- **A person**: «¿cuántos años tiene X?», «¿qué edad tiene X?», «¿cuántos
  años tenía X cuando murió?», «¿a qué edad murió X?», «edad de X»; "how
  old is X?", "how old was X when they died?", "at what age did X die?",
  "age of X". With a date of death, the age at death; without one, the age
  today, **and the reply says that no death is recorded** rather than
  saying X is alive (the rule above). Over 120 years with no death
  recorded: «No tengo ese dato» (Wikidata lacks the date, the person is not
  that old).
- **A work**: the same questions («¿cuántos años tiene Interstellar?»)
  and «¿hace cuánto salió / se estrenó / se publicó X?», «¿cuántos años
  hace que se publicó X?»; "how long ago did X come out?", "how many years
  ago was X published / released?". The years since it came out; «salió»
  / "came out" fits both films and books.
- **Years since a death** (`property = since_death`, after 0.9.0): «¿cuántos
  años hace que murió X?», «¿hace cuánto murió X?», «¿y hace cuánto
  murió?»; "how long ago did X die?", "how long has X been dead?". «X murió
  el 13 de julio de 1954, hace 72 años.» With no death recorded: «No tengo
  ese dato».
- **Exact when the dates are**: a full date gives whole years, counted to
  the day. A year alone (stored as 1 January) gives «unos N años» /
  "about N". A work from this year: «salió en 2027» / "came out in 2027",
  with no count.
- One date per thing: a person's birth before a work's publication when a
  thing has both (none does in the pack).
- **Declines a name the pack does not hold**, instead of saying it does not
  know: «¿cuántos años tiene tu madre?», «¿cuántos años tiene un siglo?»
  are not this skill's when an entities pack is attached (without one, the
  reply says there is no pack, as for any question), and the turn goes on as
  if no rule had matched (as the loose patterns of `entities.works` do). So
  a misspelt name gets no "did you mean?" here. This applies to density
  too («¿qué densidad tiene el agua?»).
- Follow-ups: «¿y cuántos años tiene?», «¿qué edad tenía?», «¿a qué edad
  murió?»; "how old is she?", "how old was he when he died?".

```text
[es] U: ¿cuántos años tenía Frida Kahlo cuando murió?
     T: Frida Kahlo murió el 13 de julio de 1954, con 47 años.
[es] U: ¿qué edad tiene Mary-Kate Olsen?
     T: Mary-Kate Olsen tiene 40 años: nació el 13 de junio de 1986 y Wikidata no registra su muerte.
[en] U: how long ago did Interstellar come out?
     T: Interstellar came out in 2014, about 13 years ago.
```

## entities.country

**Recognises** — «¿qué moneda se usa en X?», «¿cuál es la moneda de X?»,
«¿qué idioma se habla en X?», «¿cuál es la lengua oficial de X?». English:
"what currency does X use?", "what language do they speak in X?", "what is
the official language of X?".

**Slots** — `subject`; `property` (internal: `currency`,
`official_language`).

## entities.element

**Recognises** — «¿cuál es el símbolo (químico) del X?», «¿qué número
atómico tiene el X?». English: "what's the symbol for X?", "what is the
atomic number of X?".

**Slots** — `subject`; `property` (internal: `symbol`, `atomic_number`).

```text
[es] U: ¿cuál es el símbolo del oro?
     T: El símbolo del oro es Au.
```

## entities.inverse (v0.8)

**Recognises** — the inverse of a country's currency or official language,
of a river's mouth, and of an element's symbol or atomic number:

- «¿qué países usan el euro?», «¿en qué países se usa X?», «países que
  usan X», «¿dónde se usa X?»; "which countries use the euro?", "in which
  countries is X used?", "where is X used?".
- «¿en qué países se habla portugués?», «¿qué países tienen el X como
  lengua oficial?», «países de habla X», «¿dónde se habla X?»; "where is
  Portuguese spoken?", "which countries speak X?", "X-speaking countries".
- «¿qué ríos desembocan en el Mediterráneo?», «afluentes del Ebro»; "which
  rivers flow into the Danube?", "tributaries of the X".
- «¿qué elemento tiene el símbolo Fe?», «¿de qué elemento es el símbolo
  Na?»; «¿qué elemento tiene el número atómico 26?», «¿cuál es el elemento
  número 92?»; "which element has the symbol Fe?", "what is element 26?".

**Slots** — `object` (`term`, required: the thing or value named);
`property` (internal: `currency`, `official_language`, `mouth`, `symbol`,
`atomic_number`); `loose` (internal, set by the rules that may be about
anything: «¿dónde se habla X?», "where is X used?").

**Answers** — the things whose claim points at the one named, most popular
first, **at most 8, then «y N más» / "and N more"**; the element by name.
A name the pack does not hold as such is said to be unknown («No sé en qué
países se usa «el bitcoin».», unhandled); after a loose rule it is not this
skill's (declined: «¿dónde se usa la coma decimal?»). A symbol is matched
case ignored («AU» is Au). Only names the pack holds count: "the US dollar"
is not one if the pack names it only "United States dollar".

```text
[es] U: ¿qué países usan el euro?
     T: El euro es la moneda de Francia, Italia, Alemania, Finlandia, España,
        Bélgica, Grecia, Portugal y 20 más.
[es] U: ¿qué ríos desembocan en el Mediterráneo?
     T: En el mar Mediterráneo desembocan el Nilo, el Ródano, el río Ebro, …
[en] U: what is element 26?
     T: Element 26 is iron.
```

Looking up a value (a symbol, an atomic number) scans the pack's claims:
about 30 ms on a laptop; the whole turn stays under 100 ms.

## entities.compare (v0.8)

**Recognises** — one figure of two things: «¿qué tiene más habitantes, A o
B?», «¿tiene A más habitantes que B?», «¿qué es más grande, A o B?», «¿es A
más grande que B?», «¿cuál está más alto, A o B?», «¿cuál es más largo, el
A o el B?», «¿quién nació antes, A o B?», «¿quién es mayor / más joven, A o
B?»; "which has more people, A or B?", "is A bigger than B?", "which is
higher, A or B?", "which is longer, the A or the B?", "who was born first,
A or B?", "who is older / younger, A or B?". The kind may be named
(«¿qué país es más grande, A o B?», "which country is bigger, A or B?"),
the names may come first («A o B, ¿cuál tiene más habitantes?", "A or B,
which has more people?"), and the superlative between two is read as the
comparison («¿cuál es el río más largo, el A o el B?", "which is the
longest river, the A or the B?").

**Slots** — `a`, `b` (`term`, required); `property` (internal:
`population`, `area`, `elevation`, `length`, `born_on`); `order` (internal:
`later`, for "younger").

**Answers** — both values, the larger first (the earlier birth, or the
later for "younger"): «Madrid tiene más habitantes que Lyon: 3.332.035
frente a 519.127, según Wikidata (2026).». Equal values are said as a tie
(«… nacieron el mismo día: …»). Each side is the most popular thing of its
name that has the figure. A side the pack holds without the figure is named and
the other given (unhandled): «No tengo ese dato de «Frida Kahlo», así que
no puedo compararlos (Lyon: 519.127 habitantes).». When neither side has
the figure, or a side is a name the pack does not hold at all, the
question is not this skill's (declined): «¿qué es más grande, el amor o el
miedo?», «¿quién es mayor, tú o yo?».

**Does not** — compare more than two, say by how much, or read heights of
people or buildings.

## Chained questions (v0.9)

A subject can describe another thing instead of naming it. The question
is answered about the thing reached, and the reply first says each link
it followed:

```text
[es] U: ¿cuántos habitantes tiene la capital de Francia?
     T: La capital de Francia es París. París (Francia) tiene 2.103.778 habitantes, según Wikidata (2026).
[es] U: ¿cuándo nació el director de Alien?
     T: Alien es una película de Ridley Scott. Ridley Scott nació el 30 de noviembre de 1937.
[en] U: what continent is the country where Shakira was born in?
     T: Shakira was born in Barranquilla. Barranquilla is in Colombia. Colombia is in South America.
```

- **Links**, each a fact the skill already reads:
  - capital: «la capital de X», "the capital of X";
  - country (a place's country, else a person's nationality): «el país de
    X», "the country of X";
  - continent: «el continente de X»;
  - director, author: «el director / la directora de X», «el autor / la
    autora / el escritor / la escritora de X»; "the director / author /
    writer of X";
  - birthplace, place of death: «el lugar de nacimiento de X», «la ciudad
    natal de X», «el lugar donde nació / murió X»; "the birthplace of X",
    "the place where X was born / died";
  - the country of a birthplace, two links in one: «el país donde nació
    X», «el país de nacimiento de X»; "the country where X was born";
  - currency, official language: «la moneda de X», «el idioma / la lengua
    (oficial) de X»; "the currency / (official) language of X".
- **The full name first.** When the pack holds the whole subject as a name
  («El Señor de los Anillos», «Capital Federal»), it is that thing and no
  chain is read.
- **At most two links** besides the name inside them: «el país donde nació
  el director de Alien» is read; a third link is not.
- **One thing per link**: the most popular thing of the inner name that
  has what the link reads, then the first value it holds. No "which one?"
  is asked inside a chain (as `entities.works` and comparisons do not);
  the sentences of the chain show which was taken.
- **The chain's sentences** need no gender: «Alien es una película de
  Ridley Scott», «Drácula es obra de Bram Stoker», «Shakira nació en
  Barranquilla», «Lyon está en Francia».
- **A link that cannot be followed** is said, with the links followed
  before it: «Frida Kahlo nació en Coyoacán. No tengo ese dato de
  «Coyoacán».» (unhandled, the intent kept).
- **Where**: the subjects of the fact intents (`entities.place`,
  `entities.figure`, `entities.life`, `entities.country`,
  `entities.element`) and the person of `entities.works` («¿qué otras
  películas dirigió el director de Alien?»).
- **Follow-ups**: the thing reached counts as named, not the ones the
  chain passed through («¿y su superficie?» after «la capital de Francia»
  is about París, never «¿París o Francia?»).

## Lists and superlatives (v0.9)

Two intents read the stored places backwards, from a container to what
it holds:

```text
[es] U: ¿cuántos países hay en África?
     T: África tiene 54 países, según Wikidata.
[es] U: países de Sudamérica
     T: Sudamérica tiene 12 países: Brasil, Argentina, … y 2 más.
[es] U: ríos de Francia
     T: Algunos ríos de Francia: el Sena, el Loira, … .
[es] U: ¿cuál es el país más poblado de África?
     T: El país más poblado de África es Nigeria, con … habitantes, según Wikidata (2026).
[en] U: what's the longest river in the world?
     T: The longest river in the world is the Nile, at 6,650 km, according to Wikidata.
```

- **Kinds.** The pack stores no class for its things (no `instance_of`),
  so a kind is read from the facts a thing has:
  - country: a continent and a currency;
  - river: a length and a mouth;
  - island: a body of water and an area, and no length;
  - city: a population, an area, an elevation and a place it is in, at
    least 300 people per km², no capital, continent, currency, length or
    body of water, and not named as a metropolitan area, a region, a
    district or a county; this reading is loose: an island with a town
    council or a borough can pass for a city in a list;
  - division (province, state, region, community, department): what is
    directly inside a place.
- **Containers.** A continent (countries; rivers, islands and cities
  through their countries, each counted once), a country, a division (its
  divisions only), or the world (superlatives only).
- **`entities.list`**: the most popular first (cities: the most
  populous), at most ten. Countries of
  a continent are held in full, so they are counted («y 2 más», «¿cuántos
  países…?»); anything else is «algunos» / "some", never counted.
- **`entities.rank`**: the most or least of a figure: population
  («poblado», «con más habitantes», "populous"), area («extenso»;
  «grande» and «pequeño» for countries and islands), length («largo»,
  «corto»; «grande» for rivers). «La ciudad más grande» is the most
  populous. There is no least populous city (it would be a hamlet). An
  ordinal asks further down: «el segundo país más poblado del mundo»,
  «la tercera ciudad más poblada de Francia», "the second largest
  country" (second to fifth in a question; up to the tenth by follow-ups).
  The
  reply gives the figure and the snapshot. Ties go to the id. The ranking
  starts from the figure and checks kind and scope thing by thing, so a
  question costs one scan of that figure (about 50 ms on a laptop).
- **Not answered**: elevation (the pack holds no mountains), counts of
  anything but the countries of a continent (elements and municipalities
  are not held as a closed set), divisions of a division by name
  («municipios de Granada»).
- **Follow-ups**: the thing an answer names counts as named («¿y cuántos
  habitantes tiene?» after a superlative; the first listed after a list,
  the place after a count). The rest below.

### Follow-ups over lists and rankings (v0.9)

Only when the last turn answered a list or a ranking (or one of these
follow-ups), and only for `RECENT_TURNS` turns, as any follow-up:

- **Another place**: «¿y en Asia?», «¿y de Europa?», «¿y en el mundo?»
  (rankings), "what about in Europe?", "how about Italy?". The same
  question, from the first, about the place named, when the pack holds it.
  «¿y en …?» and "and in …" are a swap only here: after the time they
  stay `timezones`', after a translation `translate`'s, after a fact
  nobody's. The rule is `entities.place`'s swap rule, so the outcome
  carries that intent, the place reported as `subject`.
- **A step down the ranking**: «¿y el segundo?», «¿y la tercera?», «¿y el
  siguiente?», "and the second?", "what about the next one?".
- **Another figure or direction**: «¿y el menos poblado?», «¿y el más
  grande?», «¿y el más corto?», «¿y el segundo más extenso?», "and the
  smallest?", "and the least populous?"; from the first unless an ordinal
  says otherwise. «Grande» / "largest" is the kind's own size (area for a
  country or an island, population for a city, length for a river). A
  figure the kind is not ranked by («¿y el más largo?» after countries)
  is not entities'.
- «¿y su capital?», «¿y cuántos habitantes tiene?» are about the thing
  answered, as after any answer.

The question is kept with the thing remembered, in memory only.

```text
[es] U: ¿cuál es el país más poblado de África?
     T: El país más poblado de África es Nigeria, con … habitantes, según Wikidata (2026).
[es] U: ¿y en Asia?
     T: El país más poblado de Asia es …
[es] U: ¿y el segundo?
     T: El segundo país más poblado de Asia es India, con … habitantes, según Wikidata (2026).
[es] U: ¿y el menos poblado?
     T: El país menos poblado de Asia es …
[en] U: which countries are in Oceania?
     T: Oceania has 12 countries: Australia, New Zealand, … and 2 more.
[en] U: and in Africa?
     T: Africa has 54 countries: …
```

## Without Wikipedia (v0.9)

«¿quién es / fue X?», «háblame de X», "who was X?", "tell me about X"
stay `wikipedia.about`. When Wikipedia cannot answer and the pack holds
X, the reply is a record of what the pack holds about X, put together
from a template. This covers three cases: no network allowed (`talos`
without `--net`), Wikipedia unreachable, or no article in either
language. Otherwise the reply is `wikipedia`'s own (no network, could
not reach it, not found). The reply carries the fallback `entities`.

- **Which thing**: the most popular one the name names, as for any
  entities question. No "which one?" is asked: the record says what it is.
- **What it is** comes from the facts the thing has, since the pack holds
  no reliable class:
  - a **person** (a date of birth or an occupation): their place and date
    of birth (and of death), at most three occupations, nationalities;
  - a **work** (a director or an author): film or work, its year, its
    people;
  - an **element** (a symbol): symbol and atomic number;
  - a **language** (speakers): speakers;
  - a **country** (a capital and a currency): continent, capital,
    population;
  - a **river** (a mouth or a length): country, length, mouth;
  - any other **place** (a country or a place it is in): where it is,
    population.
- **No sentence that needs gender.** The pack has no gender and no
  demonyms. The record lists facts as labels («Ocupación: pintor.
  Nacionalidad: México.»), as `entities.life` already does, and never says
  «es un pintor mexicano».
- Figures that change carry the snapshot's year, as elsewhere. The record
  ends «Según Wikidata.» / "From Wikidata."
- The thing described is remembered for follow-ups («¿cuándo murió?»).
- **«¿y quién es?», «¿quién es él / ella?»**, "who is he / she?", with no
  name: about the person or thing the last answer named, if recent (the
  follow-ups' memory, below). Wikipedia is looked up with its name when
  it can be; otherwise this record. With nothing remembered, the subject
  is asked for (no name) or declined (a pronoun), as before.

```text
[es] U: ¿quién fue Frida Kahlo?        (sin red)
     T: Frida Kahlo (Coyoacán, 6 de julio de 1907 – Coyoacán, 13 de julio de 1954).
        Ocupación: pintor. Nacionalidad: México. Según Wikidata.
[en] U: tell me about Australia        (no network)
     T: Australia. Country in Oceania. Capital: Canberra. Population 27,614,411 (2026).
        From Wikidata.
```

## Follow-ups (v0.8)

A question that names no subject takes one of the things the last
**answered** turn that named any named, remembered in the conversation's
memory only, never written to disk, for `RECENT_TURNS` (3) turns. A turn
that was not answered («No tengo ese dato de «Narnia».») remembers
nothing; nor does a question. A turn that names no thing (the time, a
greeting) keeps what the last one named.

**What an answer names**, the thing asked about first:

- An entities answer: the thing answered about (the work, for
  `entities.work`; the person, for `entities.works`), and the one thing it
  answered when it is a thing of the pack (the capital, the birthplace, the
  one director or author; not an occupation, and nothing when there are
  several).
- A `wikipedia` answer (an article, not a "which one?"): the page's thing,
  by its Wikidata item, when the pack holds it; then the names its
  question holds, the most popular thing of each, longest names first
  («el alcalde de Madrid»: Madrid). A name does not start or end with an
  article, a preposition or a conjunction. At most three.

**Which one** — the things that have what is asked are the candidates:

- One: it is answered.
- Several: Talos asks between the first two, by name: «¿Te refieres a
  «España» o a «Madrid»?» / "Do you mean Spain or Madrid?". The answer may
  be the name or the place («la primera», "the second one"); «ninguna» /
  "neither" lets it go.
- None: the first, whose reply says it lacks it (below).

**Recognises** — without a subject, in the forms each intent's rules give:

- The year of a work: «¿de qué año es?», «¿en qué año salió?", "what year
  is it from?", "when did it come out?" — about the work named, not its
  director, though both have an age. By name too («¿de qué año es
  Casablanca?"). «¿Cuántos años tenía al morir?» is the age at death of
  the person named: «al morir» is the question's tail, never its subject.
- «¿y …?» and possessives: «¿y cuántos habitantes tiene?», «¿cuál es su
  capital?», «¿y su superficie?», «¿sus habitantes?», «¿y su moneda?»;
  "and its population?", "what about its capital?", "how many people live
  there?".
- Pronouns: «¿cuándo nació?», «¿y dónde murió?», «¿quién la dirigió?»,
  «¿quién lo escribió?», «¿qué más ha escrito?»; "when was she born?",
  "where did he die?", "who directed it?", "who wrote it?", "what else did
  he direct?". A pronoun typed where the name goes ("when was *she* born")
  counts as no name.
- **Subject swap**: «¿y de Francia?», «¿y del Ebro?», «¿y sobre Lyon?»;
  "what about France?", "how about Lyon?", "and for Japan?". The last turn's
  question is asked again about the subject named, only when the last turn
  was an answered fact about a place, figure, life, country or element, and
  only when the pack holds the name: otherwise it is not this skill's (so
  «¿y en Londres?» after the time stays `timezones`'), and a name the pack
  does not hold falls to whatever else takes it. Works and people are asked
  about by name: "what about The Matrix?" after a director is not read as a
  question about its director. The one rule for swaps is
  `entities.place`'s, so a swap's outcome carries that intent while its
  reply is the last question's. A bare «¿y Francia?» is not a swap (it
  would take too many other skills' follow-ups).

**Behaviour**

- **The reply names the thing**, as any entities answer does: «Australia
  tiene 27.614.411 habitantes…», never «Tiene…».
- **A property the thing does not have is said**, and nothing else is
  looked for: «¿cuál es su capital?» after Frida Kahlo is «No tengo ese
  dato de «Frida Kahlo».» (unhandled). After a work, «¿qué más ha
  escrito?» lists the works of its one author (or director).
- **Nothing remembered, or expired**: the subject is asked for, as before
  («¿Sobre qué lugar, persona o cosa?»).
- **A conversation is what `talos serve` finds by key, `user` or transcript
  fingerprint** (docs/API.md 2.2): an edited or regenerated earlier message
  is another conversation, and inherits no subject.
- A classifier's guess with no subject is never answered from memory: only
  the rules above are.

A subject swap continues only the thing asked about: things only named
(the capital answered, what a Wikipedia question named) have no question
to ask again.

Out of scope: follow-ups on `define` and `translate`, names in the text of
a Wikipedia article (only its question and its item count), and keeping
the subject across restarts.

```text
[es] U: ¿cuál es la capital de Australia?
     T: La capital de Australia es Canberra.
[es] U: ¿y cuántos habitantes tiene?
     T: Australia tiene 27.614.411 habitantes, según Wikidata (2026).
[es] U: ¿y de Francia?
     T: Francia tiene … habitantes, según Wikidata (2026).
[es] U: ¿cuál es la capital de España?
     T: La capital de España es Madrid.
[es] U: ¿y su moneda?
     T: La moneda de España es el euro.           (Madrid has none)
[es] U: ¿cuál es la capital de España?
     T: La capital de España es Madrid.
[es] U: ¿y cuántos habitantes tiene?
     T: ¿Te refieres a «España» o a «Madrid»?
[es] U: Madrid
     T: Madrid (España) tiene … habitantes, según Wikidata (2026).
[es] U: ¿quién es el alcalde de Madrid?
     T: (Wikipedia's article)
[es] U: ¿y cuántos habitantes tiene?
     T: Madrid (España) tiene … habitantes, según Wikidata (2026).
[en] U: who directed Interstellar?
     T: Interstellar (2014) was directed by Christopher Nolan.
[en] U: what else did he direct?
     T: Some films by Christopher Nolan: …
```

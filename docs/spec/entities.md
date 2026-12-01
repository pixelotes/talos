# Entities: facts about named things

Questions about a named thing — a film, a book — answered from an entities
pack ([ADR 0019](../adr/0019-entities-pack.md)): a Wikidata snapshot, built
offline, attached apart from the dictionary packs so that a title is never a
sense of a word. Without an entities pack the skill has nothing to answer
from and says so («No tengo datos de películas ni libros…»), unhandled with
the intent kept, as `define` does without a dictionary.

The first cut holds films with their directors and literary works with their
authors. Other families of the ADR (places, figures, lives) come later, each
as its own intent.

## Behaviour shared by the skill

- **A name to a thing.** The title is looked up as typed, in either
  language, as a title or another name (an alias, or the title before its
  subtitle: "Alien" for *Alien, el octavo pasajero*). Case, accents and
  punctuation do not matter.
- **The kind decides.** A question about a director reads only things that
  have a director; one about an author, only things that have an author.
  "¿Quién escribió Drácula?" is the novel even where a film of that name is
  more popular.
- **The most popular reading.** When several things of the right kind share
  the name, the most linked one in Wikipedia is answered, and the reply
  gives its year, so that the user can tell which it is. (Asking "which
  one?" on close ties is for a later version; ADR 0019.)
- **Unknown, said.** A name the pack does not hold, or holds only as
  something without what was asked, gets «No sé quién dirigió «X».» /
  "I don't know who wrote X." (unhandled, intent kept); nothing is
  guessed.
- **Source.** The data is Wikidata's (CC0). A director or an author does not
  change, so answers carry no date.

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
```

**Does not**
- «¿quién es / fue / era X?», "who is / was X" → `wikipedia.about`, always,
  even when X is in the pack (a director, an author, a character): this
  skill answers only questions that name what they ask for (director,
  author, and later birth, capital…), never "who is".
- «¿de qué trata X?», plots, casts, ratings: not held; unhandled.
- «¿qué películas dirigió X?» (the inverse): later.
- A title the pack does not hold: said to be unknown (see above), never
  guessed.

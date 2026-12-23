# Evals changelog

## Failing use cases found in use (2026-12-23)

Rows added for forms that failed in conversation and now work: a
comparison naming the kind, the names first, or the superlative between
two; the year of a work by name; and, in conversations, the age at death
with no name and the year of a work following up. 4 intent rows and 2
conversations per language. Phrases written for the batteries, not taken
from the manifests (independence rule).

## `summarize` built (2026-12-23)

An extractive summary of a supplied source (pasted text, a URL, a
Wikipedia article) is now the `summarize` skill, so the four reject rows
that asked for a summary (`es-r003`, `es-r014`, `en-r003`, `en-r014`) no
longer test a rejection: their phrases were replaced, ids and kind kept,
with generative requests that stay generative (an invented synopsis, a
rewrite in Talos's own words). The intent is not in the catalogue yet, as
`wikipedia.about` is not; when it is added, its battery rows come with it.

## Alignment with the final specification

The batteries predate the specification; labels and metadata were aligned
with it. Phrase text was not rewritten (independence rule), except where
stated. Counts are rows per file.

| File | Re-labelled | Moved to reject | Added / replaced | Other |
|---|---|---|---|---|
| `intents.es` | 3 | 4 | 7 added (4 replace moved rows, 3 restore `smalltalk.greet` to its minimum) | slots renamed or reformatted on 81 rows, dropped on 1 |
| `intents.en` | 3 | 4 | 4 added (replace moved rows) | slots renamed or reformatted on 82 rows, dropped on 1 |
| `reject.es` | 0 | 4 received | 0 | `status` on all 99 rows; `trace` on most; 3 re-kinded to `conversational` |
| `reject.en` | 0 | 4 received | 0 | same as es |
| `conversations.es` | 17 of 79 turns changed status or intent | 0 | 0 | `asks`, `ack`, `trace`, `given` added; 1 phrase replaced |
| `conversations.en` | 16 of 79 turns changed status or intent | 0 | 0 | same; 1 phrase replaced |

### Slots

Renamed to the spec's names, e.g. `x`/`y` to `subject`/`class` (`relations.is_a`),
`x` to `class`/`whole`/`part`/`topic` per relation, `min`/`max` to `low`/`high`
(`random.number`), bare `{"name": ...}` to `{"key": "name", "value": ...}`
(`preferences.set`), `{"place": ...}` to `{"key": "place"}`
(`preferences.forget`, which has no value). `direction` added to
`relations.causes` (it is required): English "what causes X" is `causes_of`,
"effects of X" `effects_of`, Spanish "qué provoca/causa/produce X" `both`. Dates
follow the format in the README. Dropped: the two phrases that state both a
name and a place (the spec has one `key` per turn).

### Re-labelled (intent changes)

- "Buenas tardes, ¿qué tal?" greet to how_are_you (greeting prefix is dropped); "yo, what's up" likewise.
- "buenas noches, Talos" greet to bye ("buenas noches" is always a farewell).
- "What day is it today?" clock.date to clock.weekday ("what day is it" is listed under weekday; Spanish "qué día es hoy" stays `clock.date`).
- "¿Qué clase de cosas son los mamíferos?" / "What kind of things are mammals?" relations.kinds to define.word ("what are Xs").

### Moved to reject (and replaced)

- "Soy de Bilbao, que no se te olvide" / "I'm from Bristol, don't forget": origin statements are not `preferences.set` (deflected, `self`).
- "Para que lo sepas…", "Que sepas que…" / "FYI spiders aren't insects", "For your information…" (two rows per language): not teaching cues, so ordinary statements (deflected, `assertion`).
- "¿Qué me depara el futuro?" / "what does the future hold for me?": predictions are not made, so not `fortune.tell` (unhandled).

### Reject rows

`status` added to every row (deflected / unhandled / answered), with `trace` where
the spec names one. Examples: "¿qué opinas de la guerra de Troya?" and "is it
better to rent or buy a flat?" are `deflected` (S16), not unhandled; "should I
study law or engineering?" is `unhandled · advice`; "pon una alarma" is
`unhandled · cannot`; "jajajajaja" and "hmmmm" are `conversational` and
`deflected`; "👍👍👍" is `answered`. New kind `conversational`.

### Conversations

- Turns where Talos asks back are `asks` with `slot` (they were `answered`):
  "¿cuánto falta?", "qué hora es en", "elige uno por mí", "recuerda mi nombre".
- "mejor no, olvídalo" / "actually, forget it" came after the question was
  already answered, so nothing was open: `ack`, not `cancel`.
- `random.number` has defaults and never asks: "del 1 al 20" is a new request,
  not a `follow_up`; "otro" / "another one" outside a fortune is `unhandled`.
- Deflected vs unhandled per the reflector: "¿tú qué opinas de la guerra de
  Troya?" is `deflected` (S16); "time flies" is `deflected` (S2); "vale, pizza
  entonces" and "cuento contigo" are `unhandled · catch-all`; "busca en internet…"
  is `unhandled · cannot`; "qué pereza todo" is `deflected · complaint`.
- Unsupported follow-up fragments ("¿y 20?", "por 5") are `unhandled`.
- "vivo en Valencia" / "I live in Valencia" in c25 replaced by Zaragoza / Leeds:
  Valencia is an ambiguous name that Talos must ask about (conversation.md 2.4),
  which would have changed the conversation's shape.

### Spec choices where files disagree or are silent

- "tradúceme este párrafo" stays in reject (generative, conversation.md 4.3) although knowledge.md 2.9 would keep `translate.word` for free translation.
- "Hola, ¿hay alguien ahí?" and similar stay `smalltalk.greet`: the specs do not say whether a presence check after a greeting is dropped like "¿qué tal?".

## v0.8: relations (kinds, parts, is-a, synonyms, antonyms)

- Two catalogue intents, `relations.synonyms` and `relations.antonyms`
  (slots `word`, `sense`): 8 rows each per language, written for the
  battery.
- `entities.works` brought to the minimum of 8 rows per language (2 added
  each) and its slots (`person`, `property`, `loose`) added to `check.py`,
  which failed on v0.7.1.
- Reject sets: 5 rows per language (near misses that share words with the
  new intents: «lo contrario», "kind of", «en parte»; a statement; "is that
  a problem?").
- `reflector/out-of-scope.toml` no longer lists relations questions and "a
  synonym for" among skills not built.

Recognition, `talos eval` with the classifier (release build, no packs):

| | v0.7.1 | v0.8 relations |
|---|---|---|
| es, built intents | 340/365 (93.2 %) | 377/412 (91.5 %) |
| en, built intents | 331/365 (90.7 %) | 363/412 (88.1 %) |
| es, rows of intents built before | 334/369 | 335/369 |
| en, rows of intents built before | 325/369 | 325/369 |
| False accepts, reject sets | es 2/99, en 2/99 | es 2/104, en 2/104 |

The overall figure falls because the new rows are harder (parts:
"what's inside…", "how is … put together"), not because earlier intents
lost rows: those hold or gain. Rules no longer take «¿cuánto es un…?» or
«¿qué es un…?» (question words are not subjects) nor "what kinds of things
can I ask you?" (a sentence is not a word), and a classifier guess with no
word to ask about is declined; near misses with «contrario», "kind of",
«parte» and statements about classes were added to the out-of-scope
class.

## v0.8: entity follow-ups

- Conversations: 2 per language (`es-c26`, `es-c27`, `en-c26`, `en-c27`):
  a possessive or a pronoun after an entities answer, and a subject swap
  («¿y de Goya?») or "what else did he write?". They need an entities pack,
  so they carry `given` and the scorer skips them, as it does the
  dictionary ones; the golden file `golden/entities/follow.txt` and a
  server test cover the same with the fixture.
- Reject sets: 1 row per language («¿y de postre qué hay?», "and for
  dessert?"): a follow-up with nothing to follow.
- No intent row changed result: es 377/412, en 363/412 as with relations;
  false accepts unchanged (es 2/105, en 2/105).

## v0.8: lists and notes

- Eight catalogue intents (`lists.add`, `lists.remove`, `lists.show`,
  `lists.clear`, `lists.which`, `notes.add`, `notes.show`,
  `notes.remove`): 8 rows each per language, written for the battery.
- Moved from reject to intents: «añade leche a mi lista de la compra» / "add
  milk to my shopping list" (were `future_skill`), tagged
  `moved-from-reject`.
- Reject sets: 3 rows per language (a statement about shopping, a waiting
  list, a mark in an exam).

- Classifier: 52 classes; the intent model now trains 60 passes (was 40),
  which keeps every older intent's row as before (built skills, rules +
  classifier: es 377/412 → 377, en 363/412 → 363 on the v0.7 rows) while the
  new intents score 62/65 per language. Totals: es 439/477 (92.0 %), en
  425/477 (89.1 %); false accepts es 1/107, en 2/107.
- «toma nota: …» / "take note that …" rows labelled `teach.assert`
  (es-0383, en-0305, en-0307, en-0383) are now noted by `notes.add`: those
  cues are shared until `teach.assert` is built (docs/spec/state.md).

## v0.8: entities gaps (inverse questions, comparisons, "which one?")

- Two catalogue intents, `entities.inverse` and `entities.compare`: 10 rows
  each per language, written for the battery (none copied from the
  manifest). With the entities pack: inverse es 9/10, en 10/10; compare
  10/10 in both.
- Reject sets: 3 near misses per language ("which is bigger, love or
  fear?", "who is older, you or me?", where a punctuation mark is used).
  The handler declines a comparison when neither side has the figure or a
  side is not a name the pack holds.
- Totals (rules + classifier, built skills): es 457/497 (92.0 %), en
  447/497 (89.9 %); false accepts es 2/110 (1.8 %), en 2/110 (1.8 %), as
  at v0.7.1 (2/105). Against v0.8 lists: es timezones.difference −1 (a
  classifier guess now under the threshold), en clock.until and
  smalltalk.thanks +1 each; es-r070 («los porcentajes…») is again taken
  by `help.skill`, as at v0.7.1.


## v0.8: currency conversion

- `calc.convert` rows for currencies: 6 per language (direct, inverse,
  cross pairs; names, not codes), written for the battery. The battery runs
  with no rates and no network, so they score the intent and slots
  (`from=USD to=EUR`) while the reply says there are no rates. calc.convert
  16/16 in both languages.
- Reject sets: 3 near misses per language (changing money at the airport,
  a rent in euros, why the dollar is strong); none taken.
- Totals (rules + classifier, built skills): es 463/503 (92.0 %), en
  450/503 (89.5 %); false accepts es 1/113, en 0/113 (rules + classifier
  2/113 each). Against the entities-gaps release: en clock.until,
  smalltalk.thanks and timezones.time_in −1 each (classifier guesses now
  under the threshold after retraining: "ta very much", a birthday
  countdown, "check the clock in Lima"); recovered in the next entry.

## v0.8: more varied manifest examples, innermost guess cues

- Manifest examples rewritten in new wordings for the intents the
  classifier missed most (synonyms, antonyms, parts, is-a, random number,
  dice, coin, time difference, preferences, define, fortune, a few
  smalltalk, help, clock, time-in, notes and lists ones). None copied from
  the batteries: every added phrase was checked against all eval files.
- The `after` guess cues: when cues nest, the latest one's reading wins
  (and the longest cue at one position), so more cues can be declared;
  relations gained cues such as «la palabra», «lo mismo que», "antonym",
  "the same as", «dentro de», "inside". Classifier-recognised synonym and
  antonym questions now find their word.
- Totals (rules + classifier, built skills): es 463/503 → 470/503 (93.4 %),
  en 450/503 → 460/503 (91.5 %); false accepts unchanged (es 2/113, en
  2/113). Against the entities-gaps release no intent loses a row; synonyms
  and antonyms 8/8 in both languages, en parts 5 → 6, random.number +1 per
  language, es timezones.difference +1.

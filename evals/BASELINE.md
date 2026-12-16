# Baseline: rules only

Recorded 2026-11-25 at the close of v0.1 (commit `94c2e1c`), with
`cargo run --release -p talos -- eval`. Recognition is by rules alone; there
is no classifier yet. **A baseline for v0.2, not a gate.**

## Intent batteries

| | Spanish | English |
|---|---|---|
| All intents (380 rows per language) | 99 correct, 26.1 % | 96 correct, 25.3 % |
| Intents of the seven built skills (200 rows, 20 intents) | 99 correct, 49.5 % | 96 correct, 48.0 % |

The 180 remaining rows per language belong to skills that do not exist yet
(`define`, `relations`, `teach`, `translate`, `preferences`, `timezones`) and
score zero by construction. The second row is the meaningful one: with rules
alone, about half of the held-out phrasings of a built skill are recognised.

Per intent, built skills only (correct / rows):

| Intent | es | en |
|---|---|---|
| `calc.arithmetic` | 7/10 | 7/10 |
| `calc.convert` | 9/10 | 7/10 |
| `calc.percent` | 5/10 | 7/10 |
| `clock.date` | 3/10 | 3/9 |
| `clock.now` | 5/10 | 7/10 |
| `clock.until` | 6/10 | 5/10 |
| `clock.weekday` | 5/10 | 6/11 |
| `fortune.tell` | 3/10 | 4/10 |
| `help.capabilities` | 5/10 | 3/10 |
| `help.skill` | 3/10 | 2/10 |
| `identity.nature` | 6/10 | 2/10 |
| `identity.who` | 6/10 | 7/10 |
| `random.coin` | 3/10 | 4/10 |
| `random.dice` | 5/9 | 4/10 |
| `random.number` | 4/10 | 4/10 |
| `random.pick` | 3/9 | 4/10 |
| `smalltalk.bye` | 6/11 | 5/10 |
| `smalltalk.greet` | 4/10 | 6/9 |
| `smalltalk.how_are_you` | 6/11 | 4/11 |
| `smalltalk.thanks` | 5/10 | 5/10 |

## Rejection sets

99 rows per language: text no skill should accept.

| | Spanish | English |
|---|---|---|
| False accepts | 0 (0.0 %) | 0 (0.0 %) |
| Status as the battery expects | 78 (78.8 %) | 80 (80.8 %) |

No false accept in any category (conversational, future skill, generative,
near miss, noise, open question, statement). The status mismatches are
between `deflected` and `unhandled`: the reflector's boundary, not a skill
answering. They were not broken down further here.

## Reading

- Rules are precise and narrow: nothing is accepted wrongly, half of the
  paraphrases are missed. That is the gap the classifier of v0.2 exists to
  close (targets: English ≥ 95 %, Spanish ≥ 92 %, false accepts ≤ 3 %).
- About a tenth of the intent rows are textually identical to an example in
  the specifications (see `docs/plans/M0.md`, follow-ups); they are not
  separated here.

## With the classifier (2026-11-25, v0.2 Slice A)

Same batteries, `talos eval`, after the classifier and the command and
question work were merged. Intent model: 21 classes, 21,420 features, 520 KB;
threshold 0.6, margin 0.3. The thresholds were set by cross-validation on the
training examples and have **not** been tuned against the batteries.

| | Spanish | English | Target |
|---|---|---|---|
| Intents of the built skills (200 rows), rules only | 49.5 % | 48.0 % | |
| The same, rules and classifier | **89.5 %** (179) | **89.5 %** (179) | es ≥ 92 %, en ≥ 95 % |
| Wrong intent / no intent (of 380 rows) | 11 / 190 | 11 / 190 | |
| False accepts on the rejection set (99 rows) | 1 (1.0 %), a near miss | 1 (1.0 %), a near miss | ≤ 3 % |
| Conversation battery (66 turns): bare catch-all | 31.8 % → 25.8 % | 34.8 % → 24.2 % | ≤ 15 % by v0.5 |

The 190 rows with no intent are, for 180 of them, skills that do not exist
yet. Recognition of built skills is 5.5 points short of the English target
and 2.5 short of the Spanish one; the gap between languages is zero.

A classified turn carries no captured values, so a request accepted by the
classifier is answered with the intent's defaults ("lanza tres dados" rolls
one die). Counted as correct here, because the battery scores the intent.

## After Slice C (2026-11-25): nine skills

`timezones` and `preferences` are built, so their rows count as built skills
(250 rows per language, 25 intents). Model retrained; thresholds unchanged
and still not tuned against the batteries.

| | Spanish | English | Target |
|---|---|---|---|
| Intents of the built skills, rules only | 51.2 % | 50.4 % | |
| The same, rules and classifier | **87.2 %** (218) | **86.8 %** (217) | es ≥ 92 %, en ≥ 95 % |
| Wrong intent / no intent (of 380 rows) | 11 / 151 | 10 / 153 | |
| False accepts on the rejection set (99 rows) | 3 (3.0 %) | 2 (2.0 %) | ≤ 3 % |
| Conversation battery (66 turns): bare catch-all | 15.2 % | 12.1 % | ≤ 15 % by v0.5 |

All false accepts are near misses. The two new skills are the weakest:
`timezones.difference` 60 % in Spanish, `preferences.set` 70 % in Spanish,
`preferences.forget` and `preferences.get` 70 % in English. The side-effect
rule holds `preferences.set` and `preferences.forget` back on purpose: the
classifier may only offer them for confirmation.

## Close of v0.2 (2026-11-25, after Slice D)

About 900 more training examples and 108 more rules for the weak intents,
written without sight of the batteries; `/calc` reaches percentages and
conversions; places are checked against the place table. Rows whose text
also appears in the specification are now tagged `in-spec` (41 Spanish, 47
English), and the report gives the figure without them.

| | Spanish | English | Target |
|---|---|---|---|
| Built skills, rules only | 55.6 % | 54.0 % | |
| Built skills, rules and classifier | **88.4 %** (221 of 250) | **87.2 %** (218 of 250) | es ≥ 92 %, en ≥ 95 % |
| The same, rows not in the specification | 86.3 % (183 of 212) | 84.5 % (175 of 207) | |
| Wrong intent / no intent (of 380 rows) | 11 / 148 | 8 / 154 | |
| False accepts (99 rows) | 4 (4.0 %), one of them by a rule | 2 (2.0 %) | ≤ 3 % |
| Conversation battery: bare catch-all | 15.2 % | 12.1 % | ≤ 15 % by v0.5 |

**The targets are not met.** Spanish is 3.6 points short and English 7.8;
Spanish false accepts are one row over.

Thresholds, tuned against the batteries as ADR 0008 allows:

| Threshold / margin | es | en | False accepts es / en |
|---|---|---|---|
| 0.7 / 0.3 | 86.8 % | 84.8 % | 2 / 1 |
| **0.6 / 0.3** (kept) | 88.4 % | 87.2 % | 4 / 2 |
| 0.5 / 0.2 | 89.2 % | 89.2 % | 4 / 2 |
| 0.45 / 0.15 | 89.2 % | 89.6 % | 5 / 4 |

0.5 / 0.2 scores better here but changes two golden turns for the worse
("testing 1 2 3" is taken as a sum instead of a presence check), so 0.6 / 0.3
stays. No threshold reaches the targets: the gap is in the examples and the
features, not in where the line is drawn.

Floors, held by `crates/talos/tests/eval.rs` on every test run: built-skill
accuracy ≥ 87 % (es) and ≥ 86 % (en); held-out ≥ 85 % and ≥ 83 %; false
accepts ≤ 4 and ≤ 3.

## v0.9, slice 6: recognition (2026-12-16)

Written without sight of the batteries (only the counts `talos eval` prints:
by intent, cause and tag). Means of seeds 1–5 over 543 rows per language:

| | Spanish | English | Target (plan v0.9) |
|---|---|---|---|
| Before slice 6 | 93.9 % (509.8) | 92.1 % (500.0) | |
| After slice 6 | **94.25 %** (511.8) | **92.78 %** (503.8) | es ≥ 93 %, en ≥ 93.5 % (aim 95 %) |
| False accepts (113 rows), every seed | 2 | 2 (was 3 on one seed) | ≤ 3 |
| New 0.9 intents (lists, rankings, ordinals) | 100 % | 100 % | ≥ 90 % |

What moved it: rules for more of the spec's phrasings of `teach.forget`,
`teach.list`, `relations.is_a` and `relations.parts` (and its yes/no form,
«¿la guitarra tiene cuerdas?», now answered); about 170 examples written
from the specs, long and indirect ones among them; the classifier trying
the request inside a lead-in when the whole message is not accepted
(MODEL.md §4); and 19 phrases taken out of the out-of-scope corpus because
a built skill now answers them (a capital, an author, a population, who
made Talos).

What did not: more lead-ins for the wrapper list, and the remaining
time-difference forms (both right by the spec, neither changed a row).
Threshold and margin, re-checked by 5-fold cross-validation on the training
corpus: 0.50 or 0.45 gain under a point of intents and cost more in
out-of-scope accepted (15 % → 17–19 %), so 0.55 / 0.25 stays.

**English stays 0.7 points (about 4 rows) short of 93.5 %.** The misses
left are mostly the classifier ranking out-of-scope first (9–11 a
language) and the right intent below the threshold; one seed to the next
moves a language by up to 3 rows. Without reading the rows, what remains is
classifier noise and phrasings no spec names: this is the ceiling of this
approach for now.

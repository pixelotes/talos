//! `relations`: how words and concepts relate, from the knowledge store
//! (docs/spec/knowledge.md, `relations`): whether X is a kind of Y (a
//! bounded climb over `is_a` and `instance_of`), the kinds of X, the parts
//! of X (its own and those of its nearest class that has some), and the
//! synonyms and antonyms of a word (the other words of its sense; the
//! `antonym_of` claims of the sense, or of the head adjective it is
//! `similar_to`).
//!
//! A word is resolved as `define` resolves it (2.1), and a sense chosen as
//! 2.2 says, with structural fit first: only the senses that have what was
//! asked are candidates, and when one is left it is the one. Lists are
//! capped and say how many more there are; a concept with no word in the
//! conversation's language is counted, never translated. Every answer
//! that rests on missing knowledge is `Unable` (2.4, 2.9).

use talos_core::{Call, Context, Message, Skill, SkillResult};

/// The `relations` handler.
#[derive(Debug, Default)]
pub(crate) struct Relations;

const SKILL: &str = "relations";

const REPLIES: &[&str] = &[
    "is_a_yes",
    "is_a_path",
    "is_a_long",
    "is_a_no",
    "is_a_no_bare",
    "is_a_no_longer",
    "is_a_unknown",
    "is_a_unknown_bare",
    "is_a_deep",
    "ask_class",
    "ask_subject",
    "kinds",
    "kinds_none",
    "parts",
    "parts_inherited",
    "parts_only_inherited",
    "parts_none",
    "has_part_yes",
    "has_part_inherited",
    "has_part_no",
    "has_part_unknown",
    "ask_class_kinds",
    "ask_whole",
    "synonyms",
    "synonyms_none",
    "antonyms",
    "antonyms_none",
    "ask_word",
    "unknown",
    "no_dictionary",
    "ask_sense",
    "p_sense",
    "p_more",
    "p_unnamed",
    "p_foreign",
    "p_a",
    "p_an",
    "p_month",
    "word_and",
    "word_or",
];

impl Skill for Relations {
    fn id(&self) -> &'static str {
        SKILL
    }

    fn replies(&self) -> &'static [&'static str] {
        REPLIES
    }

    fn handle(&self, cx: &mut Context<'_>, call: &Call<'_>) -> SkillResult {
        // A classifier's guess that found no word to ask about ("pues yo
        // opino lo contrario", «elimina el hecho de que…»): not a question
        // about words, and not worth asking back.
        if cx.guessed() && !["subject", "pair", "class", "whole", "word"].iter().any(|s| call.slots.contains_key(*s)) {
            return SkillResult::Decline;
        }
        #[cfg(feature = "knowledge")]
        {
            let Some(k) = cx.knowledge() else {
                return no_dictionary(call);
            };
            // An entities pack alone holds names, not words.
            if !k.has_vocabulary() {
                return no_dictionary(call);
            }
            let result = match call.intent.as_str() {
                "relations.is_a" => imp::is_a(cx, k, call),
                "relations.kinds" => imp::list(cx, k, call, imp::Ask::Kinds),
                "relations.parts" => match (
                    crate::dict::text(call.slots, "whole"),
                    crate::dict::text(call.slots, "part"),
                ) {
                    (Some(whole), Some(part)) => imp::has_part(cx, k, call, whole, part),
                    _ => imp::list(cx, k, call, imp::Ask::Parts),
                },
                "relations.synonyms" => imp::list(cx, k, call, imp::Ask::Synonyms),
                "relations.antonyms" => imp::list(cx, k, call, imp::Ask::Antonyms),
                _ => return SkillResult::Decline,
            };
            result.unwrap_or_else(|e| SkillResult::Fail(talos_core::SkillError(e.to_string())))
        }
        #[cfg(not(feature = "knowledge"))]
        {
            let _ = cx;
            no_dictionary(call)
        }
    }
}

/// Without a store: "no dictionary", except for an is-a question that
/// only a store could tell from something else ("are you there?" reads as
/// a pair of words; "is it a good idea?" points rather than names).
fn no_dictionary(call: &Call<'_>) -> SkillResult {
    let pointer = |slot: &str| {
        crate::dict::text(call.slots, slot).is_some_and(|w| {
            let folded = talos_core::normalise::normalise(w).folded;
            let first = folded.split_whitespace().next().unwrap_or("");
            POINTERS.contains(&folded.as_str()) || POINTERS.contains(&first)
        })
    };
    // "what kinds of things can I ask you?": a sentence, not a word.
    let sentence = ["class", "whole", "word"].iter().any(|slot| {
        crate::dict::text(call.slots, slot).is_some_and(|w| w.split_whitespace().count() > 3)
    });
    match call.intent.as_str() {
        "relations.is_a" if call.slots.contains_key("pair") || pointer("subject") => {
            SkillResult::Decline
        }
        _ if sentence => SkillResult::Decline,
        "relations.is_a" | "relations.kinds" | "relations.parts" | "relations.synonyms"
        | "relations.antonyms" => SkillResult::Unable(Message::new("no_dictionary")),
        _ => SkillResult::Decline,
    }
}

/// Words that point at something rather than name it: "is it a good
/// idea?" is not a question about the word "it".
const POINTERS: &[&str] = &[
    "it", "this", "that", "he", "she", "they", "there", "you", "i", "we", "esto", "eso", "aquello",
    "el", "ella", "ellos", "ellas", "tu", "usted", "yo", "nosotros", "todo", "algo",
    // Question words: «¿cuánto es un 7 % de 45?», «¿qué es un palíndromo?»
    // ask something else.
    "que", "quien", "quienes", "cual", "cuales", "cuanto", "cuanta", "cuantos", "cuantas", "como",
    "donde", "cuando", "what", "who", "which", "how", "where", "when", "why",
];

#[cfg(feature = "knowledge")]
mod imp {
    use std::collections::{BTreeMap, VecDeque};

    use talos_core::knowledge::{ConceptId, Knowledge, Lookup, Sense, Step, key};
    use talos_core::normalise::normalise;
    use talos_core::{Call, Context, Error, Expectation, Lang, Message, SkillResult, Value};

    use super::SKILL;
    use crate::define::imp::{choose, options};
    use crate::dict::{clean_word, join, piece, text, unquote};

    fn p(cx: &Context<'_>, lang: Lang, id: &str, vars: &[(&str, &str)]) -> String {
        piece(cx, SKILL, lang, id, vars)
    }

    /// How far `is_a` climbs: enough for WordNet's taxonomy, where "dog"
    /// reaches "animal" in seven links and the deepest chains are under
    /// twenty.
    pub(super) const DEPTH: usize = 12;

    /// How many links up from the class its classes are compared with the
    /// subject's.
    const AROUND: usize = 4;

    /// How many concepts a climb visits at most: a bound on work whatever
    /// the pack.
    const VISITS: usize = 4_000;

    /// How many words a list answer gives.
    pub(super) const LISTED: usize = 8;

    /// How many senses a "which one?" offers; past it, the best ranked
    /// sense that has an answer is taken, and named.
    const OPTIONS: usize = 4;

    /// What a list question asks for.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub(super) enum Ask {
        Kinds,
        Parts,
        Synonyms,
        Antonyms,
    }

    impl Ask {
        const fn slot(self) -> &'static str {
            match self {
                Ask::Kinds => "class",
                Ask::Parts => "whole",
                Ask::Synonyms | Ask::Antonyms => "word",
            }
        }

        const fn ask(self) -> &'static str {
            match self {
                Ask::Kinds => "ask_class_kinds",
                Ask::Parts => "ask_whole",
                Ask::Synonyms | Ask::Antonyms => "ask_word",
            }
        }
    }

    fn seconds(cx: &Context<'_>) -> i64 {
        cx.now().unix_seconds
    }

    /// A concept's name in `lang`, or its word in the other language,
    /// quoted and marked (2.7); `None` with neither.
    fn name(cx: &Context<'_>, k: &Knowledge, c: &ConceptId, lang: Lang) -> Result<Option<String>, Error> {
        if let Some(w) = own_name(k, c, lang)? {
            return Ok(Some(w));
        }
        Ok(own_name(k, c, lang.other())?.map(|w| p(cx, lang, "p_foreign", &[("word", &w)])))
    }

    /// A concept's first word in `lang` only (`Knowledge::name` falls back
    /// to the other language, which a list must not do unmarked).
    fn own_name(k: &Knowledge, c: &ConceptId, lang: Lang) -> Result<Option<String>, Error> {
        Ok(k.words(c, lang)?.into_iter().next().map(|w| w.lemma))
    }

    /// The word typed, cleaned, and what the store knows of it; `None` when
    /// it is unknown in both languages.
    fn resolve(k: &Knowledge, typed: &str, lang: Lang) -> Result<Option<(String, Lookup)>, Error> {
        let Some(word) = clean_word(typed) else {
            return Ok(None);
        };
        Ok(k.lookup(&word, lang)?.map(|found| (word, found)))
    }

    /// "a whale", "an animal" (the article by the word's first letter);
    /// «de la clase «ballena»» in Spanish, which needs no gender.
    fn a(cx: &Context<'_>, lang: Lang, word: &str) -> String {
        let vowel = normalise(word)
            .folded
            .starts_with(['a', 'e', 'i', 'o', 'u']);
        p(cx, lang, if vowel { "p_an" } else { "p_a" }, &[("word", word)])
    }

    /// Whether a captured subject only points, or starts with a question
    /// word.
    fn pointer(word: &str) -> bool {
        let folded = normalise(word).folded;
        let first = folded.split_whitespace().next().unwrap_or("");
        super::POINTERS.contains(&folded.as_str()) || super::POINTERS.contains(&first)
    }

    // --- is_a ---------------------------------------------------------

    /// A climb from a concept: the first path found to any of `targets`,
    /// whether the depth limit cut it, and the nearest class met.
    struct Climb {
        path: Option<Vec<ConceptId>>,
        cut: bool,
        nearest: Option<ConceptId>,
        /// Every concept reached, with its distance, nearest first.
        reached: Vec<(ConceptId, usize)>,
    }

    /// Breadth first over held `is_a` and `instance_of` claims valid at
    /// `at`, at most [`DEPTH`] links and [`VISITS`] concepts.
    fn climb(k: &Knowledge, from: &ConceptId, targets: &[ConceptId], at: i64) -> Result<Climb, Error> {
        let mut parent: BTreeMap<ConceptId, Option<ConceptId>> = BTreeMap::new();
        parent.insert(from.clone(), None);
        let mut reached: Vec<(ConceptId, usize)> = vec![(from.clone(), 0)];
        let mut queue: VecDeque<(ConceptId, usize)> = VecDeque::from([(from.clone(), 0)]);
        let mut nearest = None;
        let mut cut = false;
        while let Some((c, depth)) = queue.pop_front() {
            for predicate in ["is_a", "instance_of"] {
                for link in k.links(&c, predicate, true, Some(at))? {
                    if link.negated || parent.contains_key(&link.concept) {
                        continue;
                    }
                    if depth + 1 > DEPTH || parent.len() >= VISITS {
                        cut = true;
                        continue;
                    }
                    if nearest.is_none() {
                        nearest = Some(link.concept.clone());
                    }
                    parent.insert(link.concept.clone(), Some(c.clone()));
                    reached.push((link.concept.clone(), depth + 1));
                    if targets.contains(&link.concept) {
                        let mut path = vec![link.concept.clone()];
                        let mut at_node = Some(c.clone());
                        while let Some(n) = at_node {
                            at_node = parent.get(&n).cloned().flatten();
                            path.push(n);
                        }
                        path.reverse();
                        return Ok(Climb {
                            path: Some(path),
                            cut,
                            nearest,
                            reached,
                        });
                    }
                    queue.push_back((link.concept, depth + 1));
                }
            }
        }
        Ok(Climb {
            path: None,
            cut,
            nearest,
            reached,
        })
    }

    /// The subject and class of the question: as captured, or, from a
    /// `pair` ("whales fish", «delfines mamíferos»), split where both sides
    /// are known words, the subject as short as can be.
    fn sides(k: &Knowledge, call: &Call<'_>) -> Result<(Option<String>, Option<String>), Error> {
        if let Some(pair) = text(call.slots, "pair") {
            let words: Vec<&str> = pair.split_whitespace().collect();
            for i in 1..words.len() {
                let (s, c) = (words[..i].join(" "), words[i..].join(" "));
                let c = c.strip_prefix("a ").or_else(|| c.strip_prefix("an ")).unwrap_or(&c).to_owned();
                if resolve(k, &s, call.lang)?.is_some() && resolve(k, &c, call.lang)?.is_some() {
                    return Ok((Some(s), Some(c)));
                }
            }
            return Ok((None, None));
        }
        Ok((
            text(call.slots, "subject").map(unquote),
            text(call.slots, "class").map(unquote),
        ))
    }

    #[expect(clippy::too_many_lines, reason = "the answers of 2.3 and 2.4, in order")]
    pub(super) fn is_a(cx: &mut Context<'_>, k: &Knowledge, call: &Call<'_>) -> Result<SkillResult, Error> {
        let lang = call.lang;
        let (subject, class) = sides(k, call)?;
        let Some(subject) = subject.filter(|s| !pointer(s)) else {
            // "is it a good idea?", or a pair with no reading: not ours.
            return Ok(SkillResult::Decline);
        };
        let Some(class) = class else {
            return Ok(SkillResult::Ask(
                Expectation::slot("class"),
                Message::new("ask_class").var("subject", subject),
            ));
        };
        // A subject the store does not know is not a question about words
        // («¿Talos es un robot?»): left to other skills and the reflector.
        let Some((_, found)) = resolve(k, &subject, lang)? else {
            return Ok(SkillResult::Decline);
        };
        // «¿Talos es un robot?» read as the plural of *talo*: a name, not
        // a word.
        if text(call.slots, "number") == Some("sg")
            && found.senses[0]
                .features
                .as_deref()
                .is_some_and(|f| f.split(',').any(|x| x == "pl"))
        {
            return Ok(SkillResult::Decline);
        }
        let Some((class_typed, class_found)) = resolve(k, &class, lang)? else {
            return Ok(SkillResult::Unable(Message::new("unknown").var("word", class)));
        };
        let subject_lemma = found.senses[0].word.lemma.clone();
        // The class by its concept's own word («mamífero», not the plural
        // lexeme «mamíferos» the pack also has).
        let class_lemma = own_name(k, &class_found.senses[0].concept, class_found.lang)?
            .unwrap_or_else(|| class_found.senses[0].word.lemma.clone());
        cx.report("subject", Value::Text(subject_lemma.clone()));
        cx.report("class", Value::Text(class_lemma.clone()));
        let targets: Vec<ConceptId> = class_found.senses.iter().map(|s| s.concept.clone()).collect();
        let at = seconds(cx);
        let a_class = a(cx, lang, &class_lemma);
        let _ = class_typed;

        // The subject's senses of the class's part of speech first ("is a
        // whale a fish?" is about the noun), in rank order.
        let pos = class_found.senses[0].word.pos.clone();
        let mut senses: Vec<&Sense> = found.senses.iter().filter(|s| s.word.pos == pos).collect();
        senses.extend(found.senses.iter().filter(|s| s.word.pos != pos));

        // 1. A path that holds now, from the first sense that has one.
        let mut cut = false;
        // The class's own classes, a few links up from its first sense:
        // the sense of the subject closest to one of them is the one the
        // question is about, and its nearest class the fact to give when
        // the answer is not known ("whale": the mammal, not the large
        // person).
        let around: Vec<(ConceptId, usize)> = climb(k, &targets[0], &[], at)?
            .reached
            .into_iter()
            .filter(|(_, d)| *d <= AROUND)
            .collect();
        let mut nearest: Option<ConceptId> = None;
        let mut best: Option<usize> = None;
        for sense in &senses {
            let climbed = climb(k, &sense.concept, &targets, at)?;
            cut |= climbed.cut;
            let score = climbed
                .reached
                .iter()
                .filter_map(|(c, d)| around.iter().find(|(a, _)| a == c).map(|(_, e)| d + e))
                .min();
            let better = match (score, best) {
                (Some(s), Some(b)) => s < b,
                (Some(_), None) => true,
                (None, _) => nearest.is_none(),
            };
            if better && climbed.nearest.is_some() {
                nearest.clone_from(&climbed.nearest);
                if score.is_some() {
                    best = score;
                }
            }
            if let Some(path) = climbed.path {
                cx.mention(sense.concept.as_str());
                let steps = path.len() - 1;
                if steps == 1 {
                    return Ok(SkillResult::Answer(Message::new("is_a_yes")));
                }
                let mut names = Vec::new();
                for c in &path {
                    names.push(name(cx, k, c, lang)?.unwrap_or_else(|| c.as_str().to_owned()));
                }
                // The word typed names the start.
                names[0].clone_from(&subject_lemma);
                return Ok(SkillResult::Answer(if steps <= 3 {
                    Message::new("is_a_path").var("path", names.join(" › "))
                } else {
                    let short = [names[0].as_str(), names[1].as_str(), "…", names[names.len() - 1].as_str()].join(" › ");
                    Message::new("is_a_long")
                        .var("steps", steps.to_string())
                        .var("path", short)
                }));
            }
        }
        let known = nearest
            .as_ref()
            .map(|c| name(cx, k, c, lang))
            .transpose()?
            .flatten()
            .map(|n| a(cx, lang, &n));
        // 2. Contradicted: a negated claim of the subject.
        for sense in &senses {
            for link in k.links(&sense.concept, "is_a", true, Some(at))? {
                if link.negated && targets.contains(&link.concept) {
                    return Ok(SkillResult::Answer(match &known {
                        Some(known) => Message::new("is_a_no")
                            .var("subject", subject_lemma)
                            .var("known", known.clone())
                            .var("class", a_class),
                        None => Message::new("is_a_no_bare")
                            .var("subject", subject_lemma)
                            .var("class", a_class),
                    }));
                }
            }
        }
        // 3. It held once and no longer does.
        for sense in &senses {
            for link in k.links(&sense.concept, "is_a", true, None)? {
                if !link.negated
                    && targets.contains(&link.concept)
                    && let Some(until) = link.valid_to.filter(|t| *t <= at)
                {
                    let until = month_year(cx, lang, until);
                    let now_known = known.clone().unwrap_or_default();
                    return Ok(SkillResult::Answer(
                        Message::new("is_a_no_longer")
                            .var("class", a_class)
                            .var("until", until)
                            .var("known", now_known),
                    ));
                }
            }
        }
        // 4. Nothing known, or nothing within reach.
        if cut {
            return Ok(SkillResult::Unable(
                Message::new("is_a_deep").var("steps", DEPTH.to_string()),
            ));
        }
        Ok(SkillResult::Unable(match known {
            Some(known) => Message::new("is_a_unknown")
                .var("subject", subject_lemma)
                .var("class", a_class)
                .var("known", known),
            None => Message::new("is_a_unknown_bare")
                .var("subject", subject_lemma)
                .var("class", a_class),
        }))
    }

    /// "agosto de 2006", "August 2006".
    fn month_year(cx: &Context<'_>, lang: Lang, unix: i64) -> String {
        const ES: [&str; 12] = [
            "enero", "febrero", "marzo", "abril", "mayo", "junio", "julio", "agosto", "septiembre",
            "octubre", "noviembre", "diciembre",
        ];
        const EN: [&str; 12] = [
            "January", "February", "March", "April", "May", "June", "July", "August", "September",
            "October", "November", "December",
        ];
        let date = talos_core::civil::Date::from_days_since_epoch(unix.div_euclid(86_400));
        let months = if lang == Lang::Es { ES } else { EN };
        let month = months[usize::from(date.month().clamp(1, 12)) - 1];
        p(cx, lang, "p_month", &[("month", month), ("year", &date.year().to_string())])
    }

    // --- lists --------------------------------------------------------

    /// The concepts a list answer names, for one sense: own ones first,
    /// and for parts the class they are inherited from with its parts.
    struct Found {
        own: Vec<ConceptId>,
        inherited: Option<(ConceptId, Vec<ConceptId>)>,
        /// Words rather than concepts (synonyms).
        words: Vec<String>,
    }

    impl Found {
        fn is_empty(&self) -> bool {
            self.own.is_empty() && self.inherited.is_none() && self.words.is_empty()
        }
    }

    fn held(k: &Knowledge, c: &ConceptId, predicate: &str, forward: bool, at: i64) -> Result<Vec<ConceptId>, Error> {
        Ok(k.links(c, predicate, forward, Some(at))?
            .into_iter()
            .filter(|l| !l.negated)
            .map(|l| l.concept)
            .collect())
    }

    /// How many kinds of a class are weighed and listed or counted: a
    /// bound on work for classes with hundreds of kinds.
    const SORTED: usize = 400;

    /// How many classes up parts are inherited from.
    const INHERIT: usize = 3;

    fn answer_of(k: &Knowledge, sense: &Sense, ask: Ask, lang: Lang, at: i64) -> Result<Found, Error> {
        let c = &sense.concept;
        let mut out = Found {
            own: Vec::new(),
            inherited: None,
            words: Vec::new(),
        };
        match ask {
            Ask::Kinds => {
                let mut kinds = held(k, c, "is_a", false, at)?;
                for i in held(k, c, "instance_of", false, at)? {
                    if !kinds.contains(&i) {
                        kinds.push(i);
                    }
                }
                // The kinds that have most kinds of their own first ("oak"
                // before "Oxandra lanceolata"): no frequencies are packed,
                // and a broad class is the one people name. Stable, so
                // ties keep the pack's order; only the first [`SORTED`]
                // are weighed.
                kinds.truncate(SORTED);
                let mut weighed = Vec::with_capacity(kinds.len());
                for kind in kinds {
                    let n = k.links(&kind, "is_a", false, Some(at))?.len()
                        + k.links(&kind, "instance_of", false, Some(at))?.len();
                    weighed.push((std::cmp::Reverse(n), kind));
                }
                weighed.sort_by_key(|(n, _)| *n);
                out.own = weighed.into_iter().map(|(_, kind)| kind).collect();
            }
            Ask::Parts => {
                out.own = held(k, c, "part_of", false, at)?;
                let excluded: Vec<ConceptId> = k
                    .links(c, "part_of", false, Some(at))?
                    .into_iter()
                    .filter(|l| l.negated)
                    .map(|l| l.concept)
                    .collect();
                out.own.retain(|x| !excluded.contains(x));
                // The nearest class with parts of its own.
                let mut level = vec![c.clone()];
                'up: for _ in 0..INHERIT {
                    let mut next = Vec::new();
                    for x in &level {
                        next.extend(held(k, x, "is_a", true, at)?);
                    }
                    for class in &next {
                        let parts: Vec<ConceptId> = held(k, class, "part_of", false, at)?
                            .into_iter()
                            .filter(|x| !out.own.contains(x) && !excluded.contains(x))
                            .collect();
                        if !parts.is_empty() {
                            out.inherited = Some((class.clone(), parts));
                            break 'up;
                        }
                    }
                    level = next;
                }
            }
            Ask::Synonyms => {
                let lemma = key(&sense.word.lemma);
                let mut words: Vec<String> = Vec::new();
                let mut push = |w: String| {
                    if key(&w) != lemma && !words.iter().any(|x| key(x) == key(&w)) {
                        words.push(w);
                    }
                };
                for w in k.words(c, lang)? {
                    push(w.lemma);
                }
                // Satellite adjectives: the words of the senses they are
                // similar to.
                for s in held(k, c, "similar_to", true, at)?.into_iter().chain(held(k, c, "similar_to", false, at)?) {
                    for w in k.words(&s, lang)? {
                        push(w.lemma);
                    }
                }
                out.words = words;
            }
            Ask::Antonyms => {
                let mut own = held(k, c, "antonym_of", true, at)?;
                own.extend(held(k, c, "antonym_of", false, at)?);
                if own.is_empty() {
                    // A satellite's antonym is its head's.
                    for head in held(k, c, "similar_to", true, at)?.into_iter().chain(held(k, c, "similar_to", false, at)?) {
                        own.extend(held(k, &head, "antonym_of", true, at)?);
                        own.extend(held(k, &head, "antonym_of", false, at)?);
                    }
                }
                let mut seen = Vec::new();
                own.retain(|x| {
                    let new = !seen.contains(x);
                    seen.push(x.clone());
                    new
                });
                out.own = own;
            }
        }
        Ok(out)
    }

    /// The names of concepts in `lang` (without the other language's), and
    /// how many had none.
    fn names(k: &Knowledge, things: &[ConceptId], lang: Lang) -> Result<(Vec<String>, usize), Error> {
        let mut out = Vec::new();
        let mut unnamed = 0;
        for t in things {
            match own_name(k, t, lang)? {
                Some(w) if !out.contains(&w) => out.push(w),
                Some(_) => {}
                None => unnamed += 1,
            }
        }
        Ok((out, unnamed))
    }

    /// "a, b, c y 4 más", capped at [`LISTED`], with the count of those
    /// that have no word in the language.
    fn listed(cx: &Context<'_>, lang: Lang, items: &[String], unnamed: usize) -> String {
        let and = p(cx, lang, "word_and", &[]);
        let shown: Vec<String> = items.iter().take(LISTED).cloned().collect();
        let more = items.len() - shown.len();
        let mut text = if more > 0 {
            let mut v = shown;
            v.push(p(cx, lang, "p_more", &[("n", &more.to_string())]));
            join(&v, &and)
        } else {
            join(&shown, &and)
        };
        if unnamed > 0 {
            text.push(' ');
            text.push_str(&p(cx, lang, "p_unnamed", &[("n", &unnamed.to_string())]));
        }
        text
    }

    /// «¿la guitarra tiene cuerdas?», "does a violin have strings?": whether
    /// the part is among the whole's own parts or its nearest class's
    /// (docs/spec/knowledge.md, relations.parts, the yes/no form). «No»
    /// only from a negated claim; otherwise nothing known says so.
    pub(super) fn has_part(
        cx: &mut Context<'_>,
        k: &Knowledge,
        call: &Call<'_>,
        whole: &str,
        part: &str,
    ) -> Result<SkillResult, Error> {
        let lang = call.lang;
        let unknown = |cx: &mut Context<'_>, slot: &str, typed: &str| {
            let shown = clean_word(typed).unwrap_or_else(|| typed.to_owned());
            cx.report(slot, Value::Text(shown.clone()));
            SkillResult::Unable(Message::new("unknown").var("word", shown))
        };
        let Some((_, found)) = resolve(k, whole, lang)? else {
            return Ok(unknown(cx, "whole", whole));
        };
        let whole_lemma = found.senses[0].word.lemma.clone();
        cx.report("whole", Value::Text(whole_lemma.clone()));
        let Some((_, part_found)) = resolve(k, part, lang)? else {
            return Ok(unknown(cx, "part", part));
        };
        let part_lemma = part_found.senses[0].word.lemma.clone();
        cx.report("part", Value::Text(part_lemma.clone()));
        let targets: Vec<&ConceptId> = part_found.senses.iter().map(|s| &s.concept).collect();
        let at = seconds(cx);
        cx.set_topic(whole_lemma.clone());
        let message = |id: &'static str| Message::new(id).var("whole", whole_lemma.clone()).var("part", part_lemma.clone());
        for sense in &found.senses {
            let f = answer_of(k, sense, Ask::Parts, lang, at)?;
            if f.own.iter().any(|c| targets.contains(&c)) {
                cx.mention(sense.concept.as_str());
                return Ok(SkillResult::Answer(message("has_part_yes")));
            }
            if let Some((class, parts)) = &f.inherited
                && parts.iter().any(|c| targets.contains(&c))
            {
                cx.mention(sense.concept.as_str());
                let class = name(cx, k, class, lang)?.unwrap_or_default();
                return Ok(SkillResult::Answer(message("has_part_inherited").var("class", class)));
            }
        }
        for sense in &found.senses {
            let excluded = k
                .links(&sense.concept, "part_of", false, Some(at))?
                .into_iter()
                .any(|l| l.negated && targets.contains(&&l.concept));
            if excluded {
                cx.mention(sense.concept.as_str());
                return Ok(SkillResult::Answer(message("has_part_no")));
            }
        }
        Ok(SkillResult::Unable(message("has_part_unknown")))
    }

    #[expect(clippy::too_many_lines, reason = "sense choice (2.2), then one answer per kind of list")]
    pub(super) fn list(cx: &mut Context<'_>, k: &Knowledge, call: &Call<'_>, ask: Ask) -> Result<SkillResult, Error> {
        let lang = call.lang;
        let slot = ask.slot();
        let typed = text(call.slots, slot)
            .map(str::to_owned)
            .or_else(|| cx.conversation().topic().map(str::to_owned));
        let Some(typed) = typed else {
            return Ok(SkillResult::Ask(Expectation::slot(slot), Message::new(ask.ask())));
        };
        let Some((word, found)) = resolve(k, &typed, lang)? else {
            // "what kinds of things can I ask you?": a sentence, not a word.
            if typed.split_whitespace().count() > 3 {
                return Ok(SkillResult::Decline);
            }
            let shown = clean_word(&typed).unwrap_or(typed);
            cx.report(slot, Value::Text(shown.clone()));
            return Ok(SkillResult::Unable(Message::new("unknown").var("word", shown)));
        };
        let _ = word;
        let lemma = found.senses[0].word.lemma.clone();
        // Synonyms and antonyms are of the word's own language; kinds and
        // parts are named in the conversation's.
        let out_lang = match ask {
            Ask::Synonyms | Ask::Antonyms => found.lang,
            Ask::Kinds | Ask::Parts => lang,
        };
        cx.report(slot, Value::Text(lemma.clone()));
        let at = seconds(cx);

        // Structural fit: only the senses that have an answer compete.
        let mut answers: Vec<(usize, Found)> = Vec::new();
        for (i, sense) in found.senses.iter().enumerate() {
            let f = answer_of(k, sense, ask, out_lang, at)?;
            if !f.is_empty() {
                answers.push((i, f));
            }
        }
        // A sense with parts of its own beats one that only inherits them.
        if answers.iter().any(|(_, f)| !f.own.is_empty() || !f.words.is_empty()) {
            answers.retain(|(_, f)| !f.own.is_empty() || !f.words.is_empty());
        }
        let remembered = cx.conversation().sense(&key(&lemma)).map(str::to_owned);
        let asked = text(call.slots, "sense").map(str::to_owned);
        let pick = |id: &str| answers.iter().position(|(i, _)| found.senses[*i].concept.as_str() == id);
        let chosen: Option<(usize, bool)> = if let Some(id) = &asked {
            pick(id).map(|j| (j, false))
        } else if let Some(id) = remembered.as_deref().and_then(pick) {
            Some((id, false))
        } else {
            match answers.len() {
                0 => None,
                1 => Some((0, false)),
                n => {
                    let senses: Vec<Sense> = answers.iter().map(|(i, _)| found.senses[*i].clone()).collect();
                    let choice = choose(cx, k, &senses, lang, "")?;
                    match choice.chosen {
                        Some((j, step)) => Some((j, step != Step::Rank)),
                        None if n > OPTIONS => Some((0, true)),
                        None => {
                            let (labels, choices) = options(k, &choice, lang, found.lang != lang)?;
                            let or = p(cx, lang, "word_or", &[]);
                            return Ok(SkillResult::Ask(
                                Expectation::choice("sense", choices),
                                Message::new("ask_sense")
                                    .var("word", lemma)
                                    .var("options", join(&labels, &or)),
                            ));
                        }
                    }
                }
            }
        };
        let Some((j, named)) = chosen else {
            let id = match ask {
                Ask::Kinds => "kinds_none",
                Ask::Parts => "parts_none",
                Ask::Synonyms => "synonyms_none",
                Ask::Antonyms => "antonyms_none",
            };
            return Ok(SkillResult::Unable(Message::new(id).var("word", lemma)));
        };
        let (index, found_list) = &answers[j];
        let sense = &found.senses[*index];
        if asked.is_some() {
            cx.remember_sense(key(&lemma), sense.concept.as_str());
            cx.report("sense", Value::Text(sense.concept.as_str().to_owned()));
        }
        cx.mention(sense.concept.as_str());
        cx.set_topic(lemma.clone());
        // The sense is named when several had an answer and the choice was
        // not the user's.
        let shown = if named && answers.len() > 1 {
            match crate::define::imp::label(k, &sense.concept, &k.label(&sense.concept, lang)?, lang, false) {
                Ok(l) => p(cx, lang, "p_sense", &[("word", &lemma), ("sense", &l)]),
                Err(_) => lemma.clone(),
            }
        } else {
            lemma.clone()
        };
        let reply = match ask {
            Ask::Synonyms => {
                Message::new("synonyms").var("list", listed(cx, out_lang, &found_list.words, 0))
            }
            Ask::Kinds | Ask::Antonyms => {
                let (items, unnamed) = names(k, &found_list.own, out_lang)?;
                if items.is_empty() {
                    let id = if ask == Ask::Kinds { "kinds_none" } else { "antonyms_none" };
                    return Ok(SkillResult::Unable(Message::new(id).var("word", shown)));
                }
                let id = if ask == Ask::Kinds { "kinds" } else { "antonyms" };
                Message::new(id).var("list", listed(cx, out_lang, &items, unnamed))
            }
            Ask::Parts => {
                let (own, own_unnamed) = names(k, &found_list.own, lang)?;
                let inherited = match &found_list.inherited {
                    Some((class, parts)) => {
                        let (items, unnamed) = names(k, parts, lang)?;
                        let class = name(cx, k, class, lang)?;
                        match (class, items.is_empty()) {
                            (Some(class), false) => Some((class, listed(cx, lang, &items, unnamed))),
                            _ => None,
                        }
                    }
                    None => None,
                };
                match (own.is_empty(), inherited) {
                    (true, None) => {
                        return Ok(SkillResult::Unable(Message::new("parts_none").var("word", shown)));
                    }
                    (false, None) => Message::new("parts").var("list", listed(cx, lang, &own, own_unnamed)),
                    (false, Some((class, inherited))) => Message::new("parts_inherited")
                        .var("list", listed(cx, lang, &own, own_unnamed))
                        .var("class", class)
                        .var("inherited", inherited),
                    (true, Some((class, inherited))) => Message::new("parts_only_inherited")
                        .var("class", class)
                        .var("inherited", inherited),
                }
            }
        };
        Ok(SkillResult::Answer(reply.var("word", shown)))
    }
}

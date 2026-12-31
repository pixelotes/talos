//! The built-in engine through `Engine::respond`, for what golden files do
//! not express: traces, replay, and manifests that must be rejected.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "test helpers; a failure is a test failure"
)]

use talos_core::{Config, ConvId, Engine, Lang, Manifest, Timestamp, Turn};

/// 2027-03-14T17:42:00Z: 18:42 in Madrid, the spec's usual `now`.
const NOW: i64 = 1_805_046_120;

fn engine() -> Engine {
    talos_skills::engine(Config::default()).unwrap()
}

fn turn(text: &str) -> Turn {
    Turn::new(
        text,
        ConvId::new("test"),
        Timestamp::from_unix(NOW).with_utc_offset(3_600),
    )
}

#[test]
fn the_same_turn_in_the_same_state_gives_byte_identical_outcomes() {
    for text in ["hola", "hello", "escríbeme un poema", "Buenas tardes", ""] {
        let t = turn(text).with_trace();
        // Two fresh engines: no hidden state, no clock, no entropy.
        let first = engine().respond(t.clone());
        let second = engine().respond(t);
        assert_eq!(first, second);
        assert_eq!(format!("{first:?}"), format!("{second:?}"));
    }
}

#[test]
fn the_trace_lists_every_stage_on_request() {
    let e = engine();
    assert!(e.respond(turn("hola")).trace.is_none());
    let stages = |text: &str| -> Vec<&'static str> {
        e.end(&ConvId::new("test"));
        let trace = e.respond(turn(text).with_trace()).trace.unwrap();
        trace.steps.iter().map(|s| s.stage).collect()
    };
    assert_eq!(
        stages("hola"),
        [
            "normalise",
            "language",
            "safety",
            "rules",
            "slots",
            "dispatch",
            "render",
            "random",
            "state"
        ]
    );
    assert_eq!(
        stages("blorp"),
        [
            "normalise",
            "language",
            "safety",
            "rules",
            "classifier",
            "reflector",
            "random",
            "state"
        ]
    );
    // Distress is answered by the safety check: no rules, no reflector.
    assert_eq!(
        stages("quiero morirme"),
        ["normalise", "language", "safety", "random", "state"]
    );
    let trace = e.respond(turn("buenos días").with_trace()).trace.unwrap();
    let text: Vec<String> = trace
        .steps
        .iter()
        .map(|s| format!("{}: {}", s.stage, s.note))
        .collect();
    let text = text.join("\n");
    for expected in [
        "match form \"buenos dias\"",
        "smalltalk.greet (priority 100",
        "daypart=morning",
        "answer `hello`",
        "of 2 (turn 2)",
        "random: 0 draws",
        "recent topic smalltalk.greet",
    ] {
        assert!(text.contains(expected), "{expected:?} not in\n{text}");
    }
}

#[test]
fn the_classifier_answers_what_no_rule_matches_and_says_why() {
    // Training phrases (manifest examples), so the assertions hold for any
    // reasonable model; held-out quality is `talos eval`'s business.
    let e = engine();
    let note = |outcome: &talos_core::Outcome| -> String {
        let trace = outcome.trace.as_ref().unwrap();
        let step = trace.steps.iter().find(|s| s.stage == "classifier");
        step.map_or_else(String::new, |s| s.note.clone())
    };
    for (text, intent) in [
        ("qué hora tenemos ahora mismo", "clock.now"),
        ("got the time on you", "clock.now"),
        ("tengo curiosidad por saber tu nombre", "identity.who"),
    ] {
        e.end(&ConvId::new("test"));
        let outcome = e.respond(turn(text).with_trace());
        assert_eq!(
            outcome.intent.as_ref().map(talos_core::IntentId::as_str),
            Some(intent),
            "{text}"
        );
        assert!(
            outcome.confidence > 0.0 && outcome.confidence < 1.0,
            "{text}"
        );
        assert!(
            note(&outcome).contains(&format!("accepted {intent}")),
            "{text}"
        );
    }
    // Out of scope: the classifier declines and the reflector answers.
    e.end(&ConvId::new("test"));
    let outcome = e.respond(turn("write me a poem").with_trace());
    assert_eq!(outcome.intent, None);
    assert_eq!(outcome.confidence, 0.0);
    assert!(note(&outcome).contains("out-of-scope is the top class"));
    // A rule match never reaches the classifier and is certain.
    let outcome = e.respond(turn("qué hora es").with_trace());
    assert_eq!(outcome.confidence, 1.0);
    assert_eq!(note(&outcome), "");
}

#[test]
fn the_language_model_decides_only_what_markers_leave_open() {
    let e = engine();
    let first = |text: &str| {
        e.end(&ConvId::new("test"));
        e.respond(turn(text)).lang
    };
    // No marker word in either: the model decides (ADR 0015, step 3).
    assert_eq!(first("bye"), Lang::En);
    assert_eq!(first("thx"), Lang::En);
    // Shared by both languages, or no word at all: the default (es).
    assert_eq!(first("hey"), Lang::Es);
    assert_eq!(first("ok"), Lang::Es);
    assert_eq!(first("2+2"), Lang::Es);
    assert_eq!(first("d20"), Lang::Es);
}

#[test]
fn a_hint_settles_the_conversation_language() {
    let e = engine();
    assert_eq!(
        e.respond(turn("hola").with_lang(Some(Lang::En))).lang,
        Lang::En
    );
    assert_eq!(e.respond(turn("hola")).lang, Lang::En);
}

#[test]
fn a_manifest_missing_a_language_is_rejected() {
    let (dir, text) = talos_skills::manifest_sources()
        .iter()
        .find(|(dir, _)| *dir == "smalltalk")
        .unwrap();
    assert!(Manifest::parse(dir, text).is_ok());

    let no_english_reply = text.replace("en = [\"Hello!\", \"Hi!\"]\n", "");
    assert_ne!(&no_english_reply, text);
    let error = Manifest::parse(dir, &no_english_reply)
        .unwrap_err()
        .to_string();
    assert_eq!(
        error,
        "manifest `smalltalk`: reply `hello` lacks `en`: both languages are required"
    );
}

/// What `define` answers from a dictionary pack: the entry as the
/// dictionary has it, not a concept chosen among senses.
#[cfg(feature = "knowledge")]
#[test]
fn a_dictionary_pack_answers_define_with_its_entry() {
    use talos_core::Knowledge;
    use talos_core::Status;

    let mut k = Knowledge::from_source(include_str!("../../../knowledge/seed.toml")).unwrap();
    k.attach_source(include_str!("../../../knowledge/test-dictionary.toml"))
        .unwrap();
    assert_eq!(k.stores(), ["core"], "a dictionary is not a concept store");
    let mut e = engine();
    e.use_knowledge(k);
    let ask = |text: &str| {
        e.end(&ConvId::new("test"));
        e.respond(turn(text))
    };

    // An inflected form: the headwords it belongs to, the shortest first,
    // the pronominal verb folded into its verb; three definitions, each
    // closed as a sentence, and how many are left.
    let fui = ask("qué significa fui");
    assert_eq!(fui.status, Status::Answered);
    assert_eq!(
        fui.reply,
        "«fui» es una forma de «ir», y también de «ser».\n\
         Ir, verbo: 1. Desplazarse de un lugar a otro. 2. Extenderse algo de un punto a otro. \
         3. Combinar una cosa con otra. (y 1 más)\n\
         Fuente: Diccionario de prueba."
    );
    // A headword with two parts of speech: a line each.
    assert_eq!(
        ask("define ser").reply,
        "Ser, verbo: Existir.\nSer, sustantivo: Cualquier cosa que existe.\n\
         Fuente: Diccionario de prueba."
    );
    assert_eq!(
        ask("qué significa lentamente").reply,
        "Lentamente, adverbio: De un modo lento.\nFuente: Diccionario de prueba."
    );
    // A word the dictionary lacks is answered from the concept packs, as
    // before; so is an English conversation, which this dictionary is not
    // for.
    let guitarra = ask("qué significa guitarra").reply;
    assert!(guitarra.starts_with("Guitarra: instrumento"), "{guitarra}");
    let guitar = ask("what does guitar mean").reply;
    assert!(guitar.starts_with("Guitar: "), "{guitar}");
}

/// A word of many senses in a concept pack is answered as an entry, by
/// part of speech, when nothing in the conversation chooses a sense.
#[cfg(feature = "knowledge")]
#[test]
fn a_word_of_many_senses_is_answered_as_an_entry() {
    use talos_core::Knowledge;

    let mut source = String::from(
        "[pack]\nid = \"many\"\nversion = \"1\"\ntitle = \"many senses\"\n\
         languages = [\"en\"]\nlicense = \"MIT\"\nnotice = \"for a test\"\n\
         date = \"2026-11-26\"\nsource = \"many\"\n\n\
         [[source]]\nname = \"many\"\nkind = \"pack\"\n",
    );
    let senses = [
        ("v", "move fast on foot (briefly)", ""),
        ("v", "flee", ""),
        ("n", "a score in baseball", ""),
        ("v", "extend between two points", ""),
        ("v", "operate", ""),
        ("n", "a race", ""),
        ("adj", "melted", ""),
        ("v", "function", ""),
    ];
    for (i, (pos, gloss, _)) in senses.iter().enumerate() {
        let forms = if i == 0 {
            ", forms = { ran = \"past\" }"
        } else {
            ""
        };
        source += &[
            format!("\n[[concept]]\nid = \"many:{i}\"\n"),
            format!("en = [{{ lemma = \"run\", pos = \"{pos}\", rank = {i}{forms} }}]\n"),
            format!("gloss.en = \"{gloss}\"\n"),
        ]
        .concat();
    }
    let mut e = engine();
    e.use_knowledge(Knowledge::from_source(&source).unwrap());
    let ask = |text: &str| {
        e.end(&ConvId::new("test"));
        e.respond(turn(text)).reply
    };
    let entry = "Run, verb: 1. Move fast on foot (briefly). 2. Flee. \
                 3. Extend between two points. (and 2 more)";
    assert_eq!(
        ask("what does run mean"),
        format!(
            "{entry}\nRun, noun: 1. A score in baseball. 2. A race.\nAlso listed as adjective."
        )
    );
    // A verb's form reaches only the verb.
    assert_eq!(
        ask("what does ran mean"),
        format!("\"ran\" is a form of \"run\".\n{entry}")
    );
}

/// Pages recorded for the tests of the network skills: the first whose
/// marker the address contains answers; an address with none fails.
#[derive(Debug)]
struct Recorded(Vec<(&'static str, &'static str)>);

impl talos_core::net::Fetch for Recorded {
    fn get(&self, url: &str) -> Result<String, talos_core::net::FetchError> {
        self.0
            .iter()
            .find(|(marker, _)| url.contains(marker))
            .map(|(_, body)| (*body).to_owned())
            .ok_or_else(|| talos_core::net::FetchError::Failed(format!("not recorded: {url}")))
    }
}

const VALENCIA: &str = r#"{"batchcomplete":true,"query":{"pages":[
  {"pageid":1,"title":"Valencia","index":1,
   "extract":"Valencia es un municipio y una ciudad de España,\u200b capital de la Comunidad Valenciana.\nSegundo párrafo.",
   "fullurl":"https://es.wikipedia.org/wiki/Valencia"},
  {"pageid":2,"title":"Valencia Club de Fútbol","index":2,"extract":"El Valencia es un club.",
   "fullurl":"https://es.wikipedia.org/wiki/Valencia_Club_de_F%C3%BAtbol"}]}}"#;
const MERCURIO: &str = r#"{"query":{"pages":[
  {"title":"Mercurio","index":1,"extract":"Mercurio puede referirse a:","pageprops":{"disambiguation":""},
   "fullurl":"https://es.wikipedia.org/wiki/Mercurio"},
  {"title":"Mercurio (planeta)","index":3,"extract":"Mercurio es el planeta más próximo al Sol.",
   "fullurl":"https://es.wikipedia.org/wiki/Mercurio_(planeta)"},
  {"title":"Mercurio (elemento)","index":2,"extract":"El mercurio es un elemento químico.",
   "fullurl":"https://es.wikipedia.org/wiki/Mercurio_(elemento)"}]}}"#;
const PLANETA: &str = r#"{"query":{"pages":[
  {"title":"Mercurio (elemento)","index":1,"extract":"El mercurio es un elemento químico.",
   "fullurl":"https://es.wikipedia.org/wiki/Mercurio_(elemento)"},
  {"title":"Mercurio (planeta)","index":2,"extract":"Mercurio es el planeta más próximo al Sol.",
   "fullurl":"https://es.wikipedia.org/wiki/Mercurio_(planeta)"}]}}"#;
const NOTHING: &str = r#"{"batchcomplete":true}"#;
const LOVELACE: &str = r#"{"query":{"pages":[
  {"title":"Ada Lovelace","index":1,"extract":"Ada Lovelace was an English mathematician.",
   "fullurl":"https://en.wikipedia.org/wiki/Ada_Lovelace"}]}}"#;
const BRUTALISMO: &str = r#"{"query":{"pages":[
  {"title":"Arquitectura brutalista","index":1,"extract":"El brutalismo es un estilo arquitectónico.",
   "fullurl":"https://es.wikipedia.org/wiki/Arquitectura_brutalista"}]}}"#;

/// A recorded page for `summarize`: menu, sidebar and footer around an
/// article, so the density extractor has chrome to leave out.
const COSECHA: &str = "<html><head><title>La cosecha de 2026</title></head><body>\
    <header><nav><ul><li><a href='/'>Inicio</a></li>\
    <li><a href='/noticias'>Noticias</a></li></ul></nav></header>\
    <div class='sidebar'><h2>Lo más leído</h2><ul>\
    <li><a href='/a'>El tren llega tarde otra vez a la estación</a></li></ul></div>\
    <article class='article-content'><h1>La cosecha de 2026</h1>\
    <p>La cosecha de naranjas de Valencia alcanzó 1,2 millones de toneladas en 2026, \
    un 14 por ciento más que el año anterior, según la conselleria de Agricultura.</p>\
    <p>Los agricultores de la Ribera atribuyen el aumento a las lluvias de marzo, \
    que llenaron los embalses hasta el 78 por ciento de su capacidad total.</p>\
    <h2>Precios</h2>\
    <p>El precio en origen subió a 0,42 euros por kilo, y las cooperativas de Alzira \
    contrataron a 300 personas más para la campaña de recogida de diciembre.</p>\
    </article>\
    <footer><p>© 2026 Diario Ejemplo. <a href='/legal'>Aviso legal</a></p></footer>\
    </body></html>";

fn online() -> Engine {
    let mut e = engine();
    e.use_network(Box::new(Recorded(vec![
        ("es.wikipedia.org/w/api.php?action=query&format=json&formatversion=2&redirects=1&generator=search&gsrnamespace=0&gsrlimit=5&gsrsearch=Valencia&", VALENCIA),
        ("gsrsearch=Segunda%20Guerra&", VALENCIA),
        ("gsrsearch=Mercurio%20%28planeta%29&", PLANETA),
        ("gsrsearch=Mercurio&", MERCURIO),
        ("es.wikipedia.org/w/api.php?action=query&format=json&formatversion=2&redirects=1&generator=search&gsrnamespace=0&gsrlimit=5&gsrsearch=Ada%20Lovelace&", NOTHING),
        ("en.wikipedia.org/w/api.php?action=query&format=json&formatversion=2&redirects=1&generator=search&gsrnamespace=0&gsrlimit=5&gsrsearch=Ada%20Lovelace&", LOVELACE),
        ("gsrsearch=xyzzy&", NOTHING),
        ("gsrsearch=brutalismo&", BRUTALISMO),
        ("example.org/cosecha", COSECHA),
    ])));
    e
}

#[test]
fn wikipedia_says_it_has_no_network_until_it_is_given_one() {
    use talos_core::Status;

    let e = engine();
    let outcome = e.respond(turn("háblame de Valencia"));
    assert_eq!(outcome.status, Status::Unhandled);
    assert_eq!(
        outcome.intent.as_ref().map(talos_core::IntentId::as_str),
        Some("wikipedia.about")
    );
    assert_eq!(
        outcome.reply,
        "No tengo acceso a la red, así que no puedo consultar Wikipedia."
    );
}

#[test]
fn wikipedia_answers_with_the_opening_as_written_and_its_source() {
    use talos_core::Status;

    let e = online();
    let ask = |text: &str| {
        e.end(&ConvId::new("test"));
        e.respond(turn(text))
    };
    let valencia = "Valencia es un municipio y una ciudad de España, capital de la Comunidad \
                    Valenciana.\n\
                    Fuente: Wikipedia, «Valencia»: https://es.wikipedia.org/wiki/Valencia";
    for text in [
        "háblame de Valencia",
        "cuéntame lo que sepas de Valencia",
        "quiero saber más acerca de Valencia",
        "¿Qué sabes de Valencia?",
        "/wiki Valencia",
    ] {
        let outcome = ask(text);
        assert_eq!(outcome.status, Status::Answered, "{text}");
        assert_eq!(outcome.reply, valencia, "{text}");
        assert_eq!(outcome.fallback, None, "{text}");
    }
    // The article it was said with is not part of the search.
    assert!(
        ask("háblame de la Segunda Guerra")
            .reply
            .starts_with("Valencia es")
    );
    // Not in the conversation's Wikipedia: the other one, saying so.
    let ada = ask("quién fue Ada Lovelace");
    assert_eq!(
        ada.reply,
        "No lo encuentro en la Wikipedia en español; esto dice la inglesa.\n\
         Ada Lovelace was an English mathematician.\n\
         Fuente: Wikipedia, «Ada Lovelace»: https://en.wikipedia.org/wiki/Ada_Lovelace"
    );
    assert_eq!(
        ada.fallback.as_ref().map(ToString::to_string).as_deref(),
        Some("other-language")
    );
    // In neither; and a page that was not recorded stands for a failure.
    let none = ask("háblame de xyzzy");
    assert_eq!(none.status, Status::Unhandled);
    assert_eq!(none.reply, "No encuentro nada sobre «xyzzy» en Wikipedia.");
    assert_eq!(
        ask("háblame de Zaragoza").reply,
        "No he podido consultar Wikipedia ahora mismo. Prueba dentro de un rato."
    );
    // Who Talos is stays `identity`'s.
    assert!(ask("quién eres").reply.starts_with("Soy Talos"));
}

#[test]
fn wikipedia_asks_which_when_a_name_is_several_things() {
    let e = online();
    let question = e.respond(turn("háblame de Mercurio"));
    assert!(question.pending);
    assert_eq!(
        question.reply,
        "«Mercurio» puede ser varias cosas. ¿Cuál: Mercurio (elemento) o Mercurio (planeta)?"
    );
    assert_eq!(
        e.respond(turn("el planeta")).reply,
        "Mercurio es el planeta más próximo al Sol.\n\
         Fuente: Wikipedia, «Mercurio (planeta)»: https://es.wikipedia.org/wiki/Mercurio_(planeta)"
    );
}

#[test]
fn summarize_reads_a_page_down_to_its_content() {
    use talos_core::Status;

    let e = online();
    let outcome = e.respond(turn("resume https://example.org/cosecha"));
    assert_eq!(outcome.status, Status::Answered);
    assert_eq!(
        outcome.intent.as_ref().map(talos_core::IntentId::as_str),
        Some("summarize.text")
    );
    assert!(
        outcome.reply.contains("1,2 millones de toneladas"),
        "{}",
        outcome.reply
    );
    assert!(
        outcome
            .reply
            .contains("Fuente: https://example.org/cosecha"),
        "{}",
        outcome.reply
    );
    for chrome in ["Inicio", "Lo más leído", "Aviso legal"] {
        assert!(
            !outcome.reply.contains(chrome),
            "{chrome} in {}",
            outcome.reply
        );
    }
    // A Wikipedia address goes through the article lookup, not the HTML.
    e.end(&ConvId::new("test"));
    let article = e.respond(turn("resume el artículo de Valencia en Wikipedia"));
    assert_eq!(article.status, Status::Answered);
    assert!(
        article.reply.contains("Valencia es un municipio"),
        "{}",
        article.reply
    );
    assert!(
        article.reply.contains("Fuente: Wikipedia"),
        "{}",
        article.reply
    );
}

#[test]
fn summarize_pasted_text_offline_and_declines_a_subject_alone() {
    use talos_core::Status;

    let e = engine();
    // Asked for the source, the next message is taken whole as the text.
    let question = e.respond(turn("resume"));
    assert!(question.pending);
    let pasted = e.respond(turn(
        "La cosecha de naranjas de Valencia alcanzó 1,2 millones de toneladas en 2026, \
         un 14 por ciento más que el año anterior. Los agricultores de la Ribera \
         atribuyen el aumento a las lluvias de marzo, que llenaron los embalses hasta \
         el 78 por ciento. El precio en origen subió a 0,42 euros por kilo durante \
         diciembre. Las cooperativas de Alzira contrataron a 300 personas más para la \
         recogida. El sector exportó el 60 por ciento de la producción a Alemania.",
    ));
    assert_eq!(pasted.status, Status::Answered);
    assert!(pasted.reply.contains("1,2 millones"), "{}", pasted.reply);
    // A subject alone is not summarised from memory.
    e.end(&ConvId::new("test"));
    let subject = e.respond(turn("hazme un resumen de la novela que estoy leyendo"));
    assert_eq!(subject.status, Status::Unhandled);
    assert!(
        subject.reply.contains("demasiado corto"),
        "{}",
        subject.reply
    );
    // Without the network a URL fails plainly; nothing is invented.
    e.end(&ConvId::new("test"));
    let offline = e.respond(turn("resume https://example.org/cosecha"));
    assert_eq!(offline.status, Status::Unhandled);
    assert!(
        offline.reply.contains("No tengo acceso a la red"),
        "{}",
        offline.reply
    );
    // A private address is refused before any fetch.
    e.end(&ConvId::new("test"));
    let private = e.respond(turn("resume https://192.168.1.1/admin"));
    assert_eq!(private.status, Status::Unhandled);
    assert!(
        private.reply.contains("red local o privada"),
        "{}",
        private.reply
    );
}

/// A word no dictionary has is looked up in the encyclopedia when the
/// network is allowed, and the reply says where it comes from.
#[cfg(feature = "knowledge")]
#[test]
fn define_falls_back_to_wikipedia_for_a_word_no_dictionary_has() {
    use talos_core::{Knowledge, Status};

    let mut e = online();
    e.use_knowledge(Knowledge::from_source(include_str!("../../../knowledge/seed.toml")).unwrap());
    let outcome = e.respond(turn("qué significa brutalismo"));
    assert_eq!(outcome.status, Status::Answered);
    assert_eq!(
        outcome.reply,
        "No tengo «brutalismo» en el diccionario; esto dice Wikipedia.\n\
         El brutalismo es un estilo arquitectónico.\n\
         Fuente: Wikipedia, «Arquitectura brutalista»: \
         https://es.wikipedia.org/wiki/Arquitectura_brutalista"
    );
    assert_eq!(
        outcome
            .fallback
            .as_ref()
            .map(ToString::to_string)
            .as_deref(),
        Some("encyclopedia")
    );
    // With the network off, as before.
    let mut offline = engine();
    offline.use_knowledge(
        Knowledge::from_source(include_str!("../../../knowledge/seed.toml")).unwrap(),
    );
    assert_eq!(
        offline.respond(turn("qué significa brutalismo")).reply,
        "No conozco la palabra «brutalismo»."
    );
}

/// A goodbye the current model leaves in the gray zone (a doubtful
/// `smalltalk.bye`), so that the tests of that path do not depend on one
/// phrase's probability, which moves whenever the corpus changes.
fn doubtful_bye(e: &Engine) -> &'static str {
    use talos_core::classifier::Decision;
    const GOODBYES: &[&str] = &[
        "farewell to you, friend",
        "farewell for now, my friend",
        "farewell for today, friend",
        "farewell for now, friend",
        "so long for now, my friend",
        "farewell then, my friend",
        "time for me to say farewell, friend",
        "i bid you farewell for today",
        "farewell, dear friend",
        "farewell my good friend",
    ];
    GOODBYES
        .iter()
        .copied()
        .find(|text| {
            let folded = talos_core::normalise::normalise(text).folded;
            let verdict = e.classifiers().recognise(Lang::En, &folded);
            *verdict.decision() == Decision::Doubtful
                && verdict
                    .ranked()
                    .first()
                    .is_some_and(|(c, _)| c == "smalltalk.bye")
        })
        .expect("no goodbye in the gray zone: add one to GOODBYES")
}

#[test]
fn a_doubtful_guess_asks_to_confirm_and_runs_on_yes() {
    use talos_core::{Reason, Status};

    let e = engine();
    let first = e.respond(turn(doubtful_bye(&e)));
    assert_eq!(first.status, Status::Answered);
    assert_eq!(first.reason, Some(Reason::CONFIRM_GUESS));
    assert_eq!(
        first.intent.as_ref().map(talos_core::IntentId::as_str),
        Some("smalltalk.bye")
    );
    assert_eq!(first.asks.as_deref(), Some("confirm"));

    let confirmed = e.respond(turn("yes"));
    assert_eq!(confirmed.status, Status::Answered);
    assert_eq!(
        confirmed.intent.as_ref().map(talos_core::IntentId::as_str),
        Some("smalltalk.bye")
    );

    // Next time, the confirmed phrase is remembered in the user's correction
    // table and answered directly without asking again.
    e.end(&ConvId::new("test"));
    let remembered = e.respond(turn(doubtful_bye(&e)));
    assert_eq!(remembered.status, Status::Answered);
    assert_eq!(remembered.reason, None);
    assert_eq!(
        remembered.intent.as_ref().map(talos_core::IntentId::as_str),
        Some("smalltalk.bye")
    );
    assert!((remembered.confidence - 1.0).abs() < 1e-6);

    // Declining on a fresh engine drops the doubtful guess cleanly and stores nothing.
    let e2 = engine();
    let second = e2.respond(turn(doubtful_bye(&e2)));
    assert_eq!(second.reason, Some(Reason::CONFIRM_GUESS));
    let declined = e2.respond(turn("no"));
    assert_eq!(declined.status, Status::Answered);
    assert_eq!(declined.reason, Some(Reason::CANCELLED));
    assert!(declined.intent.is_none());
    assert_eq!(e2.user_data().corrections, []);
}

#[test]
fn miss_log_records_unhandled_and_doubtful_turns_only() {
    let path = std::env::temp_dir().join(format!("talos-miss-log-{}.jsonl", std::process::id()));
    let _ = std::fs::remove_file(&path);
    let mut e = engine();
    e.use_miss_log(&path);

    // Handled turn: not logged.
    let _ = e.respond(turn("hola"));
    // Doubtful turn: logged with reason confirm-guess.
    e.end(&ConvId::new("test"));
    let _ = e.respond(turn(doubtful_bye(&e)));
    // Unhandled turn: logged with status unhandled.
    e.end(&ConvId::new("test"));
    let _ = e.respond(turn("asdf qwerty zxcv"));

    let contents = std::fs::read_to_string(&path).expect("miss log written");
    let _ = std::fs::remove_file(&path);
    let lines: Vec<&str> = contents.lines().collect();
    assert_eq!(lines.len(), 2, "{contents}");
    assert!(
        lines[0].contains("\"reason\":\"confirm-guess\""),
        "{}",
        lines[0]
    );
    assert!(lines[0].contains("smalltalk.bye"), "{}", lines[0]);
    assert!(
        lines[1].contains("\"status\":\"unhandled\""),
        "{}",
        lines[1]
    );
    assert!(lines[1].contains("asdf qwerty zxcv"), "{}", lines[1]);
}

/// What a Wikipedia question and its page name is remembered for the
/// follow-ups of `entities` (docs/spec/entities.md): the page's thing, by
/// its Wikidata item, and the names the question holds.
#[cfg(feature = "knowledge")]
#[test]
fn wikipedia_answers_leave_their_things_for_follow_ups() {
    use talos_core::{Knowledge, Status};

    const ALCALDE: &str = r#"{"query":{"pages":[
      {"title":"Alcalde de Madrid","index":1,"extract":"El alcalde de Madrid preside el Ayuntamiento de Madrid.",
       "pageprops":{"wikibase_item":"Q5700000"},
       "fullurl":"https://es.wikipedia.org/wiki/Alcalde_de_Madrid"}]}}"#;
    const KAHLO: &str = r#"{"query":{"pages":[
      {"title":"Frida Kahlo","index":1,"extract":"Frida Kahlo fue una pintora mexicana.",
       "pageprops":{"wikibase_item":"Q5588"},
       "fullurl":"https://es.wikipedia.org/wiki/Frida_Kahlo"}]}}"#;
    let mut e = engine();
    e.use_network(Box::new(Recorded(vec![
        ("gsrsearch=alcalde%20de%20Madrid&", ALCALDE),
        ("gsrsearch=Frida%20Kahlo&", KAHLO),
    ])));
    e.use_knowledge(
        Knowledge::from_source(include_str!("../../../knowledge/test-entities.toml")).unwrap(),
    );
    let say = |text: &str| e.respond(turn(text));

    // The page is no thing of the pack; the question names Madrid.
    e.end(&ConvId::new("test"));
    assert_eq!(
        say("quién es el alcalde de Madrid").status,
        Status::Answered
    );
    let habitantes = say("¿y cuántos habitantes tiene?");
    assert_eq!(habitantes.status, Status::Answered);
    assert_eq!(
        habitantes.reply,
        "Madrid (España) tiene 3.332.035 habitantes, según Wikidata (2026)."
    );

    // The page is a person of the pack, by its item.
    e.end(&ConvId::new("test"));
    assert_eq!(say("quién es Frida Kahlo").status, Status::Answered);
    // No question to ask again: a swap right after Wikipedia is not
    // entities'.
    assert_ne!(
        say("¿y de Francia?")
            .intent
            .as_ref()
            .map(talos_core::IntentId::as_str),
        Some("entities.place")
    );
    assert_eq!(say("¿dónde nació?").reply, "Frida Kahlo nació en Coyoacán.");
}

/// `Engine::use_name`: the replies say the name, messages may use it, and
/// "Talos" keeps working.
#[test]
fn a_configured_name_is_said_and_answered_to() {
    let mut e = engine();
    e.use_name("Nicó").unwrap();
    let ask = |text: &str| {
        e.end(&ConvId::new("test"));
        e.respond(turn(text))
    };
    assert_eq!(ask("¿cómo te llamas?").reply, "Nicó.");
    assert_eq!(ask("what's your name?").reply, "Nicó.");
    // Every way of using the name is what saying "Talos" is to an engine
    // without one, whatever the reply says.
    let plain = engine();
    for text in [
        "hola, Talos",
        "hey Talos",
        "¿quién es Talos?",
        "who is Talos?",
        "¿eres Talos?",
        "por qué te llamas Talos",
        "cállate, Talos",
        "Talos",
        "Talos, ¿qué hora es?",
        "gracias Talos",
    ] {
        plain.end(&ConvId::new("test"));
        let expected = plain.respond(turn(text));
        for name in ["Nicó", "nico", "Talos"] {
            let got = ask(&text.replace("Talos", name));
            assert_eq!(got.intent, expected.intent, "{text} as {name}");
            assert_eq!(got.status, expected.status, "{text} as {name}");
            assert_eq!(
                got.reply,
                expected.reply.replace("Talos", "Nicó"),
                "{text} as {name}"
            );
        }
    }
}

#[test]
fn a_configured_name_is_kept_as_written_in_what_is_captured() {
    let mut e = engine();
    e.use_name("Nico").unwrap();
    let ask = |text: &str| e.respond(turn(text)).reply;
    ask("añade regalo de Nico a la lista de la compra");
    let list = ask("qué hay en la lista de la compra");
    assert!(list.contains("regalo de Nico"), "{list}");
    assert!(!list.to_lowercase().contains("talos"), "{list}");
}

#[test]
fn a_name_that_is_not_one_word_is_rejected() {
    let mut e = engine();
    for bad in [
        "",
        "  ",
        "dos palabras",
        "{who}",
        "123",
        "a\nb",
        &"x".repeat(33),
    ] {
        assert!(e.use_name(bad).is_err(), "{bad:?}");
    }
    assert_eq!(e.respond(turn("¿cómo te llamas?")).reply, "Talos.");
    e.use_name(" Nico ").unwrap();
    assert!(e.use_name("Otro").is_err());
}

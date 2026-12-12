//! `lists` and `notes` against a store that counts its writes: a turn that
//! changes nothing writes nothing (docs/spec/state.md, lists; ADR 0020).

#![allow(
    clippy::unwrap_used,
    reason = "test harness; a failure is a test failure"
)]

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use talos_core::{Config, ConvId, Error, Lang, Status, Timestamp, Turn, UserData, UserStore};

#[derive(Debug, Default)]
struct Counting {
    saves: AtomicUsize,
}

/// A handle on the shared counter, for the engine to own.
#[derive(Debug)]
struct Shared(Arc<Counting>);

impl UserStore for Shared {
    fn load(&self) -> Result<UserData, Error> {
        Ok(UserData::default())
    }

    fn save(&self, _: &UserData) -> Result<(), Error> {
        self.0.saves.fetch_add(1, Ordering::SeqCst);
        Ok(())
    }
}

#[test]
fn a_turn_that_changes_nothing_writes_nothing() {
    let mut engine = talos_skills::engine(Config::default()).unwrap();
    let store = Arc::new(Counting::default());
    engine
        .use_user_store(Box::new(Shared(Arc::clone(&store))))
        .unwrap();
    let conversation = ConvId::new("lists");
    let now = Timestamp::from_unix(1_805_046_120).with_utc_offset(3_600);
    let say = |text: &str| {
        engine.respond(Turn::new(text, conversation.clone(), now).with_lang(Some(Lang::Es)))
    };
    let saves = || store.saves.load(Ordering::SeqCst);

    let outcome = say("apunta leche y pan en la lista de la compra");
    assert_eq!(outcome.status, Status::Answered, "{}", outcome.reply);
    assert_eq!(saves(), 1);
    // Reading, a duplicate, an item that is not there, a list that does not
    // exist, a "no": nothing written.
    for text in [
        "¿qué hay en la lista de la compra?",
        "añade la leche a la lista",
        "quita el café de la lista",
        "quita el pan de la lista de tareas",
        "¿qué listas tengo?",
        "¿qué notas tengo?",
        "borra la nota 3",
    ] {
        let outcome = say(text);
        assert_eq!(
            outcome.status,
            Status::Answered,
            "{text}: {}",
            outcome.reply
        );
        assert_eq!(saves(), 1, "{text} wrote");
    }
    assert_eq!(say("vacía la lista de la compra").status, Status::Answered);
    assert_eq!(say("no").status, Status::Answered);
    assert_eq!(saves(), 1, "a no wrote");
    assert_eq!(engine.user_data().lists.len(), 1);
    // A change writes once.
    say("toma nota: llamar a Eva");
    assert_eq!(saves(), 2);
    assert_eq!(engine.user_data().notes.len(), 1);
}

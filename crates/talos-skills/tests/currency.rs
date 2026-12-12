//! Currency conversion against a store that counts its writes and a network
//! that counts its requests: fresh stored rates mean no network access and
//! no disk write; stale ones are fetched once, written once, and then are
//! fresh (docs/spec/basics.md, currencies; ADR 0021).

#![allow(
    clippy::unwrap_used,
    reason = "test harness; a failure is a test failure"
)]

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use talos_core::net::{Fetch, FetchError};
use talos_core::{
    Config, ConvId, Error, Lang, Rates, Status, Timestamp, Turn, UserData, UserStore,
};

const ECB: &str = include_str!("data/ecb-eurofxref-daily.xml");

#[derive(Debug, Default)]
struct Counting {
    saves: AtomicUsize,
    fetches: AtomicUsize,
}

#[derive(Debug)]
struct Store(Arc<Counting>, UserData);

impl UserStore for Store {
    fn load(&self) -> Result<UserData, Error> {
        Ok(self.1.clone())
    }

    fn save(&self, _: &UserData) -> Result<(), Error> {
        self.0.saves.fetch_add(1, Ordering::SeqCst);
        Ok(())
    }
}

#[derive(Debug)]
struct Network(Arc<Counting>);

impl Fetch for Network {
    fn get(&self, url: &str) -> Result<String, FetchError> {
        assert!(url.starts_with("https://www.ecb.europa.eu/"), "{url}");
        self.0.fetches.fetch_add(1, Ordering::SeqCst);
        Ok(ECB.to_owned())
    }
}

fn stored(date: &str) -> UserData {
    UserData {
        rates: Some(Rates {
            date: date.to_owned(),
            checked_at: 0,
            per_euro: vec![("USD".to_owned(), "1.05".to_owned())],
        }),
        ..UserData::default()
    }
}

/// Friday 11 December 2026, 17:30 in Madrid: the 11th's rates are due.
const FRIDAY_EVENING: i64 = 1_797_006_600;

fn engine(data: UserData, counts: &Arc<Counting>) -> talos_core::Engine {
    let mut engine = talos_skills::engine(Config::default()).unwrap();
    engine
        .use_user_store(Box::new(Store(Arc::clone(counts), data)))
        .unwrap();
    engine.use_network(Box::new(Network(Arc::clone(counts))));
    engine
}

#[test]
fn fresh_rates_fetch_nothing_and_write_nothing() {
    let counts = Arc::new(Counting::default());
    let engine = engine(stored("2026-12-11"), &counts);
    let now = Timestamp::from_unix(FRIDAY_EVENING).with_utc_offset(3_600);
    for text in ["100 dólares en euros", "50 euros a dólares", "1 $ a euros"] {
        let outcome =
            engine.respond(Turn::new(text, ConvId::new("fresh"), now).with_lang(Some(Lang::Es)));
        assert_eq!(
            outcome.status,
            Status::Answered,
            "{text}: {}",
            outcome.reply
        );
        assert!(
            outcome.reply.contains("11 de diciembre"),
            "{}",
            outcome.reply
        );
    }
    assert_eq!(counts.fetches.load(Ordering::SeqCst), 0);
    assert_eq!(counts.saves.load(Ordering::SeqCst), 0);
}

#[test]
fn stale_rates_are_fetched_and_written_once() {
    let counts = Arc::new(Counting::default());
    let engine = engine(stored("2026-12-10"), &counts);
    let now = Timestamp::from_unix(FRIDAY_EVENING).with_utc_offset(3_600);
    for _ in 0..3 {
        let outcome = engine.respond(
            Turn::new("100 dólares en euros", ConvId::new("stale"), now).with_lang(Some(Lang::Es)),
        );
        assert_eq!(outcome.status, Status::Answered, "{}", outcome.reply);
        assert!(
            outcome.reply.contains("11 de diciembre"),
            "{}",
            outcome.reply
        );
    }
    assert_eq!(counts.fetches.load(Ordering::SeqCst), 1);
    assert_eq!(counts.saves.load(Ordering::SeqCst), 1);
    let rates = engine.user_data().rates.unwrap();
    assert_eq!(rates.date, "2026-12-11");
    assert_eq!(rates.checked_at, FRIDAY_EVENING);
    assert_eq!(rates.per_euro("USD"), Some("1.0820"));
}

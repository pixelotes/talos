//! Currency conversion in `calc.convert` (docs/spec/basics.md, currencies;
//! ADR 0021): at the European Central Bank's euro reference rates, kept in
//! the user's data with their date and fetched with the network only when
//! a newer publication is due.
//!
//! The ECB publishes once a day, about 16:00 CET, on TARGET working days.
//! Stored rates as recent as the latest publication due are used as they
//! are: no network, nothing written. Older ones are fetched again when the
//! front end allows the network (`talos --net`), once per publication due;
//! if that fails, the stored ones answer and the reply says they may be out
//! of date. With none, the reply says why. Answers are approximate ("about")
//! and dated: reference rates, not what a bank or a shop charges.

use talos_core::civil::{Date, easter};
use talos_core::{
    Call, Choice, Context, Expectation, Lang, Message, Rates, SkillResult, Value,
};

use super::numbers::{canonical_number, echo_number};
use super::rat::{Rat, group};
use super::units::{Resolved, resolve};

/// The ECB's daily reference rates.
pub(crate) const ECB_URL: &str = "https://www.ecb.europa.eu/stats/eurofxref/eurofxref-daily.xml";

/// One currency Talos converts: its ISO 4217 code, its minor unit (the
/// decimals an amount is rounded to), its names and how it may be typed.
#[derive(Debug)]
pub(crate) struct Currency {
    pub(crate) code: &'static str,
    minor: u64,
    es: (&'static str, &'static str),
    en: (&'static str, &'static str),
    /// In the match form: lower case, no accents.
    aliases: &'static [&'static str],
}

impl Currency {
    fn name(&self, lang: Lang, many: bool) -> &'static str {
        let (one, more) = match lang {
            Lang::Es => self.es,
            Lang::En => self.en,
        };
        if many { more } else { one }
    }
}

macro_rules! currency {
    ($code:literal, $minor:literal, $es:expr, $en:expr, [$($alias:literal),* $(,)?]) => {
        Currency { code: $code, minor: $minor, es: $es, en: $en, aliases: &[$($alias),*] }
    };
}

/// Every currency of the ECB's daily set, and the euro. The yen, won,
/// forint, króna and rupiah are written without decimals.
pub(crate) const CURRENCIES: &[Currency] = &[
    currency!("EUR", 2, ("euro", "euros"), ("euro", "euros"), ["euro", "euros", "eur", "€"]),
    currency!("USD", 2, ("dólar estadounidense", "dólares estadounidenses"), ("US dollar", "US dollars"),
        ["dolar", "dolares", "dollar", "dollars", "usd", "$", "us$", "dolar estadounidense", "dolares estadounidenses",
         "dolar americano", "dolares americanos", "us dollar", "us dollars", "american dollar", "american dollars", "buck", "bucks"]),
    currency!("JPY", 0, ("yen", "yenes"), ("yen", "yen"), ["yen", "yenes", "jpy", "¥", "yen japones", "yenes japoneses", "japanese yen"]),
    currency!("CZK", 2, ("corona checa", "coronas checas"), ("Czech koruna", "Czech korunas"),
        ["corona checa", "coronas checas", "czk", "czech koruna", "czech korunas", "czech crown", "czech crowns"]),
    currency!("DKK", 2, ("corona danesa", "coronas danesas"), ("Danish krone", "Danish kroner"),
        ["corona danesa", "coronas danesas", "dkk", "danish krone", "danish kroner", "danish crown", "danish crowns"]),
    currency!("GBP", 2, ("libra esterlina", "libras esterlinas"), ("pound sterling", "pounds sterling"),
        ["libra", "libras", "libra esterlina", "libras esterlinas", "gbp", "£", "pound", "pounds", "pound sterling",
         "pounds sterling", "british pound", "british pounds", "libra britanica", "libras britanicas", "quid"]),
    currency!("HUF", 0, ("forinto", "forintos"), ("Hungarian forint", "Hungarian forints"),
        ["forinto", "forintos", "forint", "forints", "huf", "hungarian forint", "hungarian forints"]),
    currency!("PLN", 2, ("esloti", "eslotis"), ("Polish zloty", "Polish zlotys"),
        ["esloti", "eslotis", "zloty", "zlotys", "zlotis", "pln", "polish zloty", "polish zlotys"]),
    currency!("RON", 2, ("leu rumano", "leus rumanos"), ("Romanian leu", "Romanian lei"),
        ["leu", "leus", "lei", "leu rumano", "leus rumanos", "ron", "romanian leu", "romanian lei"]),
    currency!("SEK", 2, ("corona sueca", "coronas suecas"), ("Swedish krona", "Swedish kronor"),
        ["corona sueca", "coronas suecas", "sek", "swedish krona", "swedish kronor", "swedish crown", "swedish crowns"]),
    currency!("CHF", 2, ("franco suizo", "francos suizos"), ("Swiss franc", "Swiss francs"),
        ["franco", "francos", "franco suizo", "francos suizos", "chf", "swiss franc", "swiss francs", "franc", "francs"]),
    currency!("ISK", 0, ("corona islandesa", "coronas islandesas"), ("Icelandic króna", "Icelandic krónur"),
        ["corona islandesa", "coronas islandesas", "isk", "icelandic krona", "icelandic kronur"]),
    currency!("NOK", 2, ("corona noruega", "coronas noruegas"), ("Norwegian krone", "Norwegian kroner"),
        ["corona noruega", "coronas noruegas", "nok", "norwegian krone", "norwegian kroner", "norwegian crown", "norwegian crowns"]),
    currency!("TRY", 2, ("lira turca", "liras turcas"), ("Turkish lira", "Turkish liras"),
        ["lira", "liras", "lira turca", "liras turcas", "try", "turkish lira", "turkish liras"]),
    currency!("AUD", 2, ("dólar australiano", "dólares australianos"), ("Australian dollar", "Australian dollars"),
        ["dolar australiano", "dolares australianos", "aud", "australian dollar", "australian dollars", "a$"]),
    currency!("BRL", 2, ("real brasileño", "reales brasileños"), ("Brazilian real", "Brazilian reais"),
        ["real", "reales", "real brasileno", "reales brasilenos", "brl", "brazilian real", "brazilian reais", "r$"]),
    currency!("CAD", 2, ("dólar canadiense", "dólares canadienses"), ("Canadian dollar", "Canadian dollars"),
        ["dolar canadiense", "dolares canadienses", "cad", "canadian dollar", "canadian dollars", "c$"]),
    currency!("CNY", 2, ("yuan", "yuanes"), ("Chinese yuan", "Chinese yuan"),
        ["yuan", "yuanes", "renminbi", "rmb", "cny", "yuan chino", "yuanes chinos", "chinese yuan"]),
    currency!("HKD", 2, ("dólar de Hong Kong", "dólares de Hong Kong"), ("Hong Kong dollar", "Hong Kong dollars"),
        ["dolar de hong kong", "dolares de hong kong", "hkd", "hong kong dollar", "hong kong dollars", "hk$"]),
    currency!("IDR", 0, ("rupia indonesia", "rupias indonesias"), ("Indonesian rupiah", "Indonesian rupiahs"),
        ["rupia indonesia", "rupias indonesias", "idr", "rupiah", "rupiahs", "indonesian rupiah", "indonesian rupiahs"]),
    currency!("ILS", 2, ("nuevo séquel", "nuevos séqueles"), ("Israeli shekel", "Israeli shekels"),
        ["sequel", "sequeles", "nuevo sequel", "nuevos sequeles", "shekel", "shekels", "ils", "israeli shekel", "israeli shekels"]),
    currency!("INR", 2, ("rupia india", "rupias indias"), ("Indian rupee", "Indian rupees"),
        ["rupia india", "rupias indias", "inr", "rupee", "rupees", "indian rupee", "indian rupees"]),
    currency!("KRW", 0, ("won surcoreano", "wones surcoreanos"), ("South Korean won", "South Korean won"),
        ["won", "wones", "won surcoreano", "wones surcoreanos", "krw", "korean won", "south korean won"]),
    currency!("MXN", 2, ("peso mexicano", "pesos mexicanos"), ("Mexican peso", "Mexican pesos"),
        ["peso mexicano", "pesos mexicanos", "mxn", "mexican peso", "mexican pesos"]),
    currency!("MYR", 2, ("ringit", "ringits"), ("Malaysian ringgit", "Malaysian ringgits"),
        ["ringit", "ringits", "ringgit", "ringgits", "myr", "malaysian ringgit", "malaysian ringgits"]),
    currency!("NZD", 2, ("dólar neozelandés", "dólares neozelandeses"), ("New Zealand dollar", "New Zealand dollars"),
        ["dolar neozelandes", "dolares neozelandeses", "nzd", "new zealand dollar", "new zealand dollars", "nz$"]),
    currency!("PHP", 2, ("peso filipino", "pesos filipinos"), ("Philippine peso", "Philippine pesos"),
        ["peso filipino", "pesos filipinos", "php", "philippine peso", "philippine pesos"]),
    currency!("SGD", 2, ("dólar de Singapur", "dólares de Singapur"), ("Singapore dollar", "Singapore dollars"),
        ["dolar de singapur", "dolares de singapur", "dolar singapurense", "dolares singapurenses", "sgd", "singapore dollar", "singapore dollars", "s$"]),
    currency!("THB", 2, ("bat", "bats"), ("Thai baht", "Thai baht"), ["bat", "bats", "baht", "thb", "thai baht"]),
    currency!("ZAR", 2, ("rand", "rands"), ("South African rand", "South African rand"),
        ["rand", "rands", "zar", "south african rand"]),
];

/// Names that are several currencies of the set, asked about («peso»).
const AMBIGUOUS: &[(&[&str], &[&str])] = &[
    (&["peso", "pesos"], &["MXN", "PHP"]),
    (&["corona", "coronas", "krona", "kronor", "krone", "kroner", "crown", "crowns"], &["SEK", "NOK", "DKK", "CZK", "ISK"]),
    (&["rupia", "rupias"], &["INR", "IDR"]),
];

/// Currencies the ECB does not publish, said so («bitcoin»): the first
/// word, or the whole name.
const UNSUPPORTED: &[&str] = &[
    "bitcoin", "bitcoins", "btc", "ethereum", "ether", "eth", "criptomoneda", "criptomonedas", "crypto",
    "sol", "soles", "bolivar", "bolivares", "rublo", "rublos", "ruble", "rubles", "rouble", "roubles", "dirham",
    "dirhams", "dirhames", "riyal", "riyales", "riyals", "dinar", "dinares", "dinars", "naira", "nairas",
    "cedi", "cedis", "quetzal", "quetzales", "colon", "colones", "lempira", "lempiras", "guarani", "guaranies",
    "boliviano", "bolivianos", "hryvnia", "grivna", "grivnas", "lev", "leva", "kuna", "kunas", "shilling",
    "shillings", "chelin", "chelines", "taka", "dong", "kip", "tenge", "lari", "manat", "som", "dram",
];

/// What a typed currency is.
#[derive(Debug, Clone, Copy)]
pub(crate) enum Typed {
    /// One of the set; `symbol` when it was typed as "$" alone.
    Known { currency: &'static Currency, symbol: bool },
    /// Several of the set («peso»): asked about.
    Ambiguous(&'static [&'static str]),
    /// A currency the ECB does not publish.
    Unsupported,
}

/// The match form of a currency as typed: lower case, no accents, no dots.
fn key(text: &str) -> String {
    talos_core::normalise::fold(&text.to_lowercase())
        .replace('.', "")
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

/// The currency `text` names, if it names one.
pub(crate) fn typed(text: &str) -> Option<Typed> {
    let key = key(text);
    if key.is_empty() {
        return None;
    }
    if let Some(currency) = CURRENCIES.iter().find(|c| c.aliases.contains(&key.as_str())) {
        return Some(Typed::Known {
            currency,
            symbol: key == "$",
        });
    }
    if let Some((_, codes)) = AMBIGUOUS.iter().find(|(names, _)| names.contains(&key.as_str())) {
        return Some(Typed::Ambiguous(codes));
    }
    let first = key.split(' ').next().unwrap_or("");
    // «peso argentino», «dólar taiwanés»: a currency, not one of the set.
    let family = matches!(
        first,
        "peso" | "pesos" | "dolar" | "dolares" | "dollar" | "dollars" | "corona" | "coronas" | "franco"
            | "francos" | "libra" | "libras" | "rupia" | "rupias" | "lira" | "liras"
    ) && key.contains(' ');
    if family || UNSUPPORTED.contains(&first) || UNSUPPORTED.contains(&key.as_str()) {
        return Some(Typed::Unsupported);
    }
    None
}

/// The currency of the set with this code.
fn by_code(code: &str) -> Option<&'static Currency> {
    CURRENCIES.iter().find(|c| c.code == code)
}

// --- The ECB's file -----------------------------------------------------------

/// Why the ECB's file could not be read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Malformed(pub(crate) &'static str);

/// The value of `name='…'` (or `"…"`) in a tag's text.
fn attribute<'a>(tag: &'a str, name: &str) -> Option<&'a str> {
    let mut rest = tag;
    while let Some(at) = rest.find(name) {
        let before_ok = at == 0 || rest[..at].ends_with(char::is_whitespace);
        let after = rest[at + name.len()..].trim_start();
        if before_ok && let Some(after) = after.strip_prefix('=') {
            let after = after.trim_start();
            let quote = after.chars().next()?;
            if quote == '\'' || quote == '"' {
                let body = &after[1..];
                return body.find(quote).map(|end| &body[..end]);
            }
            return None;
        }
        rest = &rest[at + name.len()..];
    }
    None
}

/// Whether `text` is a positive decimal as the ECB writes one ("1.0820").
fn is_rate(text: &str) -> bool {
    let (int, frac) = text.split_once('.').unwrap_or((text, ""));
    !int.is_empty()
        && int.bytes().all(|b| b.is_ascii_digit())
        && frac.bytes().all(|b| b.is_ascii_digit())
        && text.bytes().any(|b| matches!(b, b'1'..=b'9'))
        && text.len() <= 20
}

/// Reads the ECB's daily file: the day and each currency's rate, in the
/// order published. Only the `Cube` elements are read; no XML library.
///
/// # Errors
///
/// [`Malformed`] when there is no dated set, a rate is not a positive
/// decimal, a code is not three capital letters, or a code is repeated.
pub(crate) fn parse_ecb(xml: &str, checked_at: i64) -> Result<Rates, Malformed> {
    let mut date: Option<String> = None;
    let mut per_euro: Vec<(String, String)> = Vec::new();
    for piece in xml.split('<').skip(1) {
        let Some(tag) = piece.split('>').next() else {
            continue;
        };
        let tag = tag.trim_end_matches('/').trim();
        if !(tag == "Cube" || tag.starts_with("Cube ") || tag.starts_with("Cube\t")) {
            continue;
        }
        if let Some(time) = attribute(tag, "time") {
            if date.is_some() {
                return Err(Malformed("more than one day"));
            }
            let valid = time.len() == 10
                && time.bytes().enumerate().all(|(i, b)| {
                    if i == 4 || i == 7 { b == b'-' } else { b.is_ascii_digit() }
                });
            if !valid {
                return Err(Malformed("a day that is not a date"));
            }
            date = Some(time.to_owned());
        }
        if let Some(code) = attribute(tag, "currency") {
            let rate = attribute(tag, "rate").ok_or(Malformed("a currency without a rate"))?;
            if code.len() != 3 || !code.bytes().all(|b| b.is_ascii_uppercase()) {
                return Err(Malformed("a code that is not three capital letters"));
            }
            if !is_rate(rate) {
                return Err(Malformed("a rate that is not a positive decimal"));
            }
            if date.is_none() {
                return Err(Malformed("a rate outside a dated set"));
            }
            if per_euro.iter().any(|(c, _)| c == code) {
                return Err(Malformed("a currency given twice"));
            }
            per_euro.push((code.to_owned(), rate.to_owned()));
        }
    }
    let date = date.ok_or(Malformed("no dated set"))?;
    if per_euro.is_empty() {
        return Err(Malformed("no rates"));
    }
    Ok(Rates {
        date,
        checked_at,
        per_euro,
    })
}

// --- When the ECB publishes -----------------------------------------------------

/// When the day's rates are taken to be out: 16:00 CET, as 15:00 UTC
/// (an hour late in summer time, never early).
const PUBLISHED_AT: i64 = 15 * 3600;

/// Whether `day` is a TARGET working day: not a weekend, New Year's Day,
/// Good Friday, Easter Monday, 1 May, 25 or 26 December.
fn working_day(day: Date) -> bool {
    use talos_core::Weekday;
    if matches!(day.weekday(), Weekday::Saturday | Weekday::Sunday) {
        return false;
    }
    let easter = easter(day.year());
    let fixed = matches!((day.month(), day.day()), (1 | 5, 1) | (12, 25 | 26));
    !(fixed || day == easter.add_days(-2) || day == easter.add_days(1))
}

/// The latest publication due at `now`: its day, and the instant it was
/// due (Unix seconds).
fn latest_due(now: i64) -> (Date, i64) {
    let mut day = Date::from_days_since_epoch(now.div_euclid(86_400));
    loop {
        let due = day.days_since_epoch() * 86_400 + PUBLISHED_AT;
        if working_day(day) && due <= now {
            return (day, due);
        }
        day = day.add_days(-1);
    }
}

/// A date as the ECB writes it (`2026-12-11`).
fn parse_date(text: &str) -> Option<Date> {
    let mut parts = text.split('-');
    let year = parts.next()?.parse().ok()?;
    let month = parts.next()?.parse().ok()?;
    let day = parts.next()?.parse().ok()?;
    Date::new(year, month, day)
}

/// Why the rates used may be out of date.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Stale {
    /// No network access.
    Offline,
    /// The fetch failed, or the file could not be read.
    Failed,
}

/// The rates to answer with: the stored ones while they are as recent as
/// the latest publication due (or were checked since it was due); else
/// the ECB's, fetched and kept; else the stored ones, said to be maybe
/// out of date.
fn rates(cx: &mut Context<'_>) -> (Option<Rates>, Option<Stale>) {
    let now = cx.now().unix_seconds;
    let (due_day, due_at) = latest_due(now);
    let stored = cx.rates().cloned();
    if let Some(stored) = &stored {
        let current = parse_date(&stored.date).is_some_and(|d| d >= due_day);
        if current || stored.checked_at >= due_at {
            return (Some(stored.clone()), None);
        }
    }
    let Some(network) = cx.network() else {
        return (stored, Some(Stale::Offline));
    };
    match network.get(ECB_URL).ok().and_then(|xml| parse_ecb(&xml, now).ok()) {
        Some(fresh) => {
            cx.store_rates(fresh.clone());
            (Some(fresh), None)
        }
        None => (stored, Some(Stale::Failed)),
    }
}

// --- The conversion --------------------------------------------------------------

/// A decimal as the ECB writes it, as a rational.
fn rat(text: &str) -> Option<Rat> {
    let (int, frac) = text.split_once('.').unwrap_or((text, ""));
    let exp = i64::try_from(frac.len()).ok()?;
    Rat::from_decimal(false, &format!("{int}{frac}"), -exp).ok()
}

/// An amount of money rounded to its currency's minor unit, every decimal
/// written ("94,90").
fn money(value: &Rat, minor: u64, lang: Lang) -> String {
    let fixed = value.round_places(minor);
    let places = usize::try_from(minor).unwrap_or(0);
    let mut out = String::new();
    if fixed.neg && !fixed.is_zero() {
        out.push('-');
    }
    out.push_str(&group(&fixed.int, lang));
    if places > 0 {
        out.push(if lang == Lang::Es { ',' } else { '.' });
        let mut frac = fixed.frac.clone();
        while frac.len() < places {
            frac.push('0');
        }
        out.push_str(&frac);
    }
    out
}

/// A day as the language writes it: «11 de diciembre de 2026», "11
/// December 2026".
fn day_written(text: &str, lang: Lang) -> String {
    const ES: [&str; 12] = [
        "enero", "febrero", "marzo", "abril", "mayo", "junio", "julio", "agosto", "septiembre",
        "octubre", "noviembre", "diciembre",
    ];
    const EN: [&str; 12] = [
        "January", "February", "March", "April", "May", "June", "July", "August", "September",
        "October", "November", "December",
    ];
    let Some(date) = parse_date(text) else {
        return text.to_owned();
    };
    let month = usize::from(date.month()).saturating_sub(1).min(11);
    match lang {
        Lang::Es => format!("{} de {} de {}", date.day(), ES[month], date.year()),
        Lang::En => format!("{} {} {}", date.day(), EN[month], date.year()),
    }
}

/// The options of an ambiguous name, asked about.
fn ask_which(slot: &str, codes: &[&str], lang: Lang) -> SkillResult {
    let options: Vec<&Currency> = codes.iter().filter_map(|c| by_code(c)).collect();
    let choices = options
        .iter()
        .map(|c| {
            let mut names = vec![c.es.0.to_owned(), c.en.0.to_owned(), c.code.to_lowercase()];
            // «el mexicano», "the Philippine one": the adjective alone.
            for name in [c.es.0, c.en.0] {
                if let Some((_, adjective)) = name.split_once(' ') {
                    names.push(adjective.to_owned());
                }
                if let Some((adjective, _)) = name.rsplit_once(' ') {
                    names.push(adjective.to_owned());
                }
            }
            Choice::new(c.es.0, names)
        })
        .collect();
    let mut listed: Vec<String> = options
        .iter()
        .map(|c| format!("{} ({})", c.name(lang, false), c.code))
        .collect();
    let last = listed.pop().unwrap_or_default();
    let and = if lang == Lang::Es { " o " } else { " or " };
    let listed = if listed.is_empty() {
        last
    } else {
        format!("{}{and}{last}", listed.join(", "))
    };
    SkillResult::Ask(
        Expectation::choice(slot, choices),
        Message::new("currency_which").var("options", listed),
    )
}

/// The two currencies of a request (and whether "$" alone was typed), the
/// reply that ends it (refused, asked), or `None` when it is not about
/// money.
fn pair(call: &Call<'_>) -> Option<Result<(&'static Currency, bool, &'static Currency), SkillResult>> {
    let lang = call.lang;
    let text = |name: &str| call.slots.get(name).and_then(Value::as_text);
    let from_raw = text("from")?;
    let to_raw = text("to");
    let from = typed(from_raw);
    let to = to_raw.and_then(typed);
    let unit = |raw: &str| matches!(resolve(raw), Resolved::Unit(_) | Resolved::BareDegrees);
    // Money only when both sides are money, or the one side named is and
    // is not also a unit («libras» alone may be weight).
    match (from, to_raw, to) {
        (Some(_), Some(_), Some(_)) => {}
        (Some(_), None, _) if !unit(from_raw) => {}
        (Some(_), Some(other), None) if !unit(from_raw) && unit(other) => {
            return Some(Err(SkillResult::Unable(Message::new("currency"))));
        }
        _ => return None,
    }
    for (raw, side) in [(Some(from_raw), from), (to_raw, to)] {
        if let (Some(raw), Some(Typed::Unsupported)) = (raw, side) {
            return Some(Err(SkillResult::Unable(
                Message::new("currency_unsupported").var("currency", raw.trim()),
            )));
        }
    }
    if let Some(Typed::Ambiguous(codes)) = from {
        return Some(Err(ask_which("from", codes, lang)));
    }
    if let Some(Typed::Ambiguous(codes)) = to {
        return Some(Err(ask_which("to", codes, lang)));
    }
    let Some(Typed::Known { currency: from, symbol }) = from else {
        return None;
    };
    let to = match to {
        Some(Typed::Known { currency, .. }) => currency,
        // No target: the euro; from the euro, asked.
        _ if from.code == "EUR" => {
            return Some(Err(SkillResult::Ask(
                Expectation::slot("to"),
                Message::new("currency_target"),
            )));
        }
        _ => by_code("EUR")?,
    };
    Some(Ok((from, symbol, to)))
}

/// `calc.convert` between currencies, or `None` when the request is not
/// about money (a side that is a unit of measure, "5 libras a kilos").
pub(crate) fn handle(cx: &mut Context<'_>, call: &Call<'_>) -> Option<SkillResult> {
    let lang = call.lang;
    let text = |name: &str| call.slots.get(name).and_then(Value::as_text);
    let (from, symbol, to) = match pair(call)? {
        Ok(pair) => pair,
        Err(reply) => return Some(reply),
    };
    let amount = match text("amount") {
        None => Rat::from_int(1),
        Some(raw) => match super::convert::amount_of(raw, lang) {
            Ok(value) => value,
            Err(reply) => return Some(reply),
        },
    };
    cx.report("amount", Value::Text(canonical_number(&amount)));
    cx.report("from", Value::Text(from.code.to_owned()));
    cx.report("to", Value::Text(to.code.to_owned()));
    let (rates, stale) = rates(cx);
    let Some(rates) = rates else {
        let id = match stale {
            Some(Stale::Failed) => "currency_none_failed",
            _ => "currency_none_offline",
        };
        return Some(SkillResult::Unable(Message::new(id)));
    };
    let date = day_written(&rates.date, lang);
    let rate_of = |c: &Currency| rates.per_euro(c.code).and_then(rat);
    let (Some(from_rate), Some(to_rate)) = (rate_of(from), rate_of(to)) else {
        let missing = if rate_of(from).is_none() { from } else { to };
        return Some(SkillResult::Unable(
            Message::new("currency_missing")
                .var("currency", missing.name(lang, false))
                .var("date", date),
        ));
    };
    let Some(result) = amount.mul(&to_rate).ok().and_then(|v| v.div(&from_rate).ok()) else {
        return Some(SkillResult::Unable(Message::new("convert_too_large")));
    };
    let one = Rat::from_int(1);
    let note = if symbol {
        crate::dict::piece(cx, "calc", lang, "p_dollar", &[])
    } else {
        String::new()
    };
    let stale_note = match stale {
        Some(Stale::Offline) => crate::dict::piece(cx, "calc", lang, "p_stale_offline", &[]),
        Some(Stale::Failed) => crate::dict::piece(cx, "calc", lang, "p_stale_failed", &[]),
        None => String::new(),
    };
    let result_text = money(&result, to.minor, lang);
    let many = result_text != money(&one, to.minor, lang);
    Some(SkillResult::Answer(
        Message::new("convert_money")
            .var("note", note)
            .var(
                "verb",
                match (lang, amount == one) {
                    (Lang::Es, true) => "es",
                    (Lang::Es, false) => "son",
                    (Lang::En, _) => "is",
                },
            )
            .var("amount", echo_number(&amount, lang, "-").text)
            .var("from", from.name(lang, amount != one))
            .var("result", result_text)
            .var("to", to.name(lang, many))
            .var("date", date)
            .var("stale", stale_note),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    const FIXTURE: &str = include_str!("../../tests/data/ecb-eurofxref-daily.xml");

    #[test]
    fn the_captured_file_is_read() {
        let rates = parse_ecb(FIXTURE, 7).unwrap();
        assert_eq!(rates.date, "2026-12-11");
        assert_eq!(rates.checked_at, 7);
        assert_eq!(rates.per_euro("USD"), Some("1.0820"));
        assert_eq!(rates.per_euro("EUR"), Some("1"));
        assert!(rates.per_euro.len() >= 29);
        // Every published code is one Talos names.
        for (code, _) in &rates.per_euro {
            assert!(by_code(code).is_some(), "{code} has no name");
        }
    }

    #[test]
    fn a_malformed_file_is_refused() {
        let bad = |xml: &str| parse_ecb(xml, 0).unwrap_err().0;
        assert_eq!(bad("<html>Service unavailable</html>"), "no dated set");
        assert_eq!(bad("<Cube time='2026-12-11'></Cube>"), "no rates");
        assert_eq!(bad("<Cube currency='USD' rate='1.08'/>"), "a rate outside a dated set");
        assert_eq!(
            bad("<Cube time='2026-12-11'><Cube currency='USD' rate='-1'/>"),
            "a rate that is not a positive decimal"
        );
        assert_eq!(
            bad("<Cube time='2026-12-11'><Cube currency='USD' rate='0.000'/>"),
            "a rate that is not a positive decimal"
        );
        assert_eq!(
            bad("<Cube time='11/12/2026'><Cube currency='USD' rate='1'/>"),
            "a day that is not a date"
        );
        assert_eq!(
            bad("<Cube time='2026-12-11'><Cube currency='usd' rate='1'/>"),
            "a code that is not three capital letters"
        );
        assert_eq!(
            bad("<Cube time='2026-12-11'><Cube currency='USD' rate='1'/><Cube currency='USD' rate='2'/>"),
            "a currency given twice"
        );
        assert_eq!(
            bad("<Cube time='2026-12-11'><Cube currency='USD'/>"),
            "a currency without a rate"
        );
        let malformed = FIXTURE.replace("rate='1.0820'", "rate='1,0820'");
        assert!(parse_ecb(&malformed, 0).is_err());
    }

    #[test]
    fn publications_follow_the_target_calendar() {
        let at = |y, m, d, h: i64| Date::new(y, m, d).unwrap().days_since_epoch() * 86_400 + h * 3600;
        let day = |y, m, d| Date::new(y, m, d).unwrap();
        // Friday 11 December 2026: before 15:00 UTC, Thursday's; after, Friday's.
        assert_eq!(latest_due(at(2026, 12, 11, 14)).0, day(2026, 12, 10));
        assert_eq!(latest_due(at(2026, 12, 11, 16)).0, day(2026, 12, 11));
        // The weekend: Friday's.
        assert_eq!(latest_due(at(2026, 12, 13, 12)).0, day(2026, 12, 11));
        // Christmas and Boxing Day 2026 (Friday, Saturday): Thursday 24th's.
        assert_eq!(latest_due(at(2026, 12, 28, 10)).0, day(2026, 12, 24));
        // Easter 2027 is 28 March: Good Friday and Easter Monday are closed.
        assert_eq!(latest_due(at(2027, 3, 29, 20)).0, day(2027, 3, 25));
        // New Year's Day 2027 (Friday).
        assert_eq!(latest_due(at(2027, 1, 1, 20)).0, day(2026, 12, 31));
        // 1 May 2028 (Monday).
        assert_eq!(latest_due(at(2028, 5, 1, 20)).0, day(2028, 4, 28));
    }

    #[test]
    fn currencies_are_named_and_rounded() {
        assert!(matches!(typed("dólares"), Some(Typed::Known { currency, symbol: false }) if currency.code == "USD"));
        assert!(matches!(typed("$"), Some(Typed::Known { symbol: true, .. })));
        assert!(matches!(typed("Libras Esterlinas"), Some(Typed::Known { currency, .. }) if currency.code == "GBP"));
        assert!(matches!(typed("pesos"), Some(Typed::Ambiguous(_))));
        assert!(matches!(typed("peso argentino"), Some(Typed::Unsupported)));
        assert!(matches!(typed("bitcoin"), Some(Typed::Unsupported)));
        assert!(typed("kilos").is_none());
        let r = rat("1.0820").unwrap();
        assert_eq!(money(&r, 2, Lang::Es), "1,08");
        assert_eq!(money(&Rat::from_int(17_442), 0, Lang::Es), "17.442");
        assert_eq!(money(&Rat::from_int(1), 2, Lang::En), "1.00");
        assert_eq!(day_written("2026-12-11", Lang::Es), "11 de diciembre de 2026");
        assert_eq!(day_written("2026-12-11", Lang::En), "11 December 2026");
    }
}

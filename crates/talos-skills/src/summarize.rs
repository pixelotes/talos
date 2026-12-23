//! `summarize`: an extractive summary of what the user supplies — pasted
//! text, a page at a URL, or a Wikipedia article (the manifest says what
//! belongs here).
//!
//! The sentences are the source's own, picked by `talos-luhn` (Luhn++:
//! figures, dates and proper names score, nothing is rephrased). A page
//! is fetched through the same bounded client as `wikipedia` (HTTPS only,
//! five seconds, a megabyte; ADR 0018) and read down to its main content
//! by text density ([`html`]) before summarising, so menus and footers
//! stay out. A Wikipedia address, or an article named as such, goes
//! through the `wikipedia` skill's own lookup instead of the HTML.
//!
//! A subject alone («resume la novela que estoy leyendo») is declined with a request for
//! the text or a URL: summarising a work from memory would be generative,
//! and Talos does not generate (docs/spec/conversation.md 4.3). Without
//! the network a URL fails plainly; pasted text still summarises.
//!
//! An arbitrary URL is a new reach for the client, so the handler refuses
//! addresses that point at the local or a private network before any
//! fetch: loopback, private, link-local and reserved literals, and the
//! names that mean them (`localhost`, `*.local`, `*.internal`). What it
//! cannot see from here is where a public name resolves or redirects to;
//! that stays the client's business, and `--net` stays off until allowed.

mod html;

use std::net::IpAddr;

use talos_core::net::FetchError;
use talos_core::{Call, Context, Expectation, Lang, Message, Skill, SkillResult, Value};

use crate::dict::text;
use crate::wikipedia::{self, Found};

/// The `summarize` handler.
#[derive(Debug, Default)]
pub(crate) struct Summarize;

const SKILL: &str = "summarize";

const REPLIES: &[&str] = &[
    "summary",
    "summary_url",
    "ask_source",
    "too_short",
    "too_long",
    "no_network",
    "failed",
    "not_found",
    "no_content",
    "blocked_url",
    "wiki_not_found",
    "wiki_ambiguous",
];

/// The most pasted text summarised at once, in characters. A fetched page
/// is already capped at a megabyte by the client.
const MAX_CHARS: usize = 200_000;
/// The least text worth summarising: three sentences and this many
/// characters, so the summary is shorter than the source.
const MIN_CHARS: usize = 240;
const MIN_SENTENCES: usize = 3;
/// The longest summary, in characters: a reply, not a chapter.
const SUMMARY_CHARS: usize = 1200;

impl Skill for Summarize {
    fn id(&self) -> &'static str {
        SKILL
    }

    fn replies(&self) -> &'static [&'static str] {
        REPLIES
    }

    fn handle(&self, cx: &mut Context<'_>, call: &Call<'_>) -> SkillResult {
        match call.intent.as_str() {
            "summarize.text" => summarize(cx, call),
            _ => SkillResult::Decline,
        }
    }
}

fn summarize(cx: &mut Context<'_>, call: &Call<'_>) -> SkillResult {
    let Some(source) = text(call.slots, "source").map(clean_source) else {
        return SkillResult::Ask(Expectation::text("source"), Message::new("ask_source"));
    };
    if source.is_empty() {
        return SkillResult::Ask(Expectation::text("source"), Message::new("ask_source"));
    }
    if source.chars().count() > MAX_CHARS {
        return SkillResult::Unable(Message::new("too_long"));
    }
    let wikipedia_named = text(call.slots, "kind") == Some("wikipedia");
    if let Some(url) = parse_url(&source) {
        return match url {
            Ok(url) => {
                cx.report("source", Value::Text(url.display.clone()));
                match url.wiki {
                    Some((lang, title)) => wiki_article(cx, call.lang, &title, Some(lang)),
                    None => page(cx, &url),
                }
            }
            Err(()) => SkillResult::Unable(Message::new("blocked_url")),
        };
    }
    if wikipedia_named {
        cx.report("source", Value::Text(source.clone()));
        return wiki_article(cx, call.lang, &source, None);
    }
    // Pasted text, or a subject alone. A classifier guess at a subject is
    // not this skill's to take: the reflector owns what no rule claimed.
    if !looks_like_html(&source) && !worth_summarising(&source) {
        if cx.guessed() {
            return SkillResult::Decline;
        }
        return SkillResult::Unable(Message::new("too_short"));
    }
    match summarise_text(&source) {
        Some(summary) => SkillResult::Answer(Message::new("summary").var("text", summary)),
        None => SkillResult::Unable(Message::new("too_short")),
    }
}

/// A page at a URL: fetch, read down to the content, summarise.
fn page(cx: &mut Context<'_>, url: &ParsedUrl) -> SkillResult {
    let Some(network) = cx.network() else {
        return SkillResult::Unable(Message::new("no_network"));
    };
    let body = match network.get(&url.fetch) {
        Ok(body) => body,
        Err(FetchError::NotFound) => return SkillResult::Unable(Message::new("not_found")),
        Err(FetchError::Failed(_)) => return SkillResult::Unable(Message::new("failed")),
    };
    match summarise_text(&body) {
        Some(summary) => SkillResult::Answer(
            Message::new("summary_url")
                .var("text", summary)
                .var("url", url.display.clone()),
        ),
        None => SkillResult::Unable(Message::new("no_content")),
    }
}

/// A Wikipedia article by subject (or by the title in its address),
/// summarised by the `wikipedia` skill's own lookup and article reader.
fn wiki_article(
    cx: &mut Context<'_>,
    lang: Lang,
    subject: &str,
    article_lang: Option<Lang>,
) -> SkillResult {
    let first = article_lang.unwrap_or(lang);
    let exact = article_lang.map(|_| subject);
    let mut found = wikipedia::find(cx, subject, exact, first);
    let mut lines = Vec::new();
    if found == Found::Nothing && article_lang.is_none() {
        let other = wikipedia::find(cx, subject, None, lang.other());
        if matches!(other, Found::Article(_)) {
            lines.push(crate::dict::piece(cx, "wikipedia", lang, "p_other_language", &[]));
            found = other;
        }
    }
    match found {
        Found::Article(page) => {
            lines.push(wikipedia::article_text(cx, lang, &page));
            SkillResult::Answer(Message::new("summary").var("text", lines.join("\n")))
        }
        Found::Several(_) => {
            SkillResult::Unable(Message::new("wiki_ambiguous").var("subject", subject.to_owned()))
        }
        Found::Nothing => {
            SkillResult::Unable(Message::new("wiki_not_found").var("subject", subject.to_owned()))
        }
        Found::Failed => SkillResult::Unable(Message::new("failed")),
        Found::Off => SkillResult::Unable(Message::new("no_network")),
    }
}

/// Summarises pasted or fetched content: HTML is read down to its main
/// content first, plain text goes as it is. `None` when there is not
/// enough prose to summarise.
fn summarise_text(content: &str) -> Option<String> {
    if looks_like_html(content) {
        let extracted = html::extract(content)?;
        let sections: Vec<talos_luhn::Section<'_>> = extracted
            .sections
            .iter()
            .map(|(title, text)| talos_luhn::Section { title, text })
            .collect();
        return pick(&sections, extracted.chars());
    }
    let text = content.trim();
    if !worth_summarising(text) {
        return None;
    }
    pick(
        &[talos_luhn::Section {
            title: "",
            text,
        }],
        text.chars().count(),
    )
}

/// The Luhn++ pick over sections, capped to a reply's length. News and
/// pasted prose carry their point in the lead, so the default lead bias
/// stands; figures and names score as `talos-luhn` weighs them.
fn pick(sections: &[talos_luhn::Section<'_>], chars: usize) -> Option<String> {
    let sentences = match chars {
        0..=1_500 => 3,
        1_501..=6_000 => 5,
        _ => 6,
    };
    let options = talos_luhn::Options::new(sentences);
    // Two per section spreads a page's summary; one section (pasted text)
    // may spend the whole target.
    let per_section = if sections.len() == 1 { sentences } else { 2 };
    let mut picked: Vec<String> = talos_luhn::summarize_sections(sections, per_section, &options)
        .into_iter()
        .flat_map(|summary| summary.sentences)
        .collect();
    if picked.len() < 2 {
        return None;
    }
    while picked.len() > 1
        && picked.iter().map(|s| s.chars().count() + 1).sum::<usize>() > SUMMARY_CHARS
    {
        picked.pop();
    }
    Some(picked.join(" "))
}

/// Enough prose that a summary is shorter than the source.
fn worth_summarising(text: &str) -> bool {
    text.chars().count() >= MIN_CHARS
        && talos_luhn::split_sentences(text).len() >= MIN_SENTENCES
}

fn looks_like_html(content: &str) -> bool {
    let head: String = content.chars().take(4_096).collect::<String>().to_ascii_lowercase();
    ["<html", "<body", "<article", "<main", "<div", "<p>", "<p "]
        .iter()
        .any(|marker| head.contains(marker))
}

/// The source as typed, without the wrapping a paste or a sentence adds.
fn clean_source(source: &str) -> String {
    let source = source.trim();
    for (open, close) in [("<", ">"), ("\"", "\""), ("«", "»")] {
        if let Some(inner) = source.strip_prefix(open).and_then(|s| s.strip_suffix(close)) {
            return inner.trim().to_owned();
        }
    }
    source.to_owned()
}

/// A URL the user gave, normalised for the HTTPS-only client.
struct ParsedUrl {
    /// What to fetch.
    fetch: String,
    /// What to name as the source: the fetched address.
    display: String,
    /// Set when the address is a Wikipedia article: its language and title.
    wiki: Option<(Lang, String)>,
}

/// Reads `source` as a URL, when it is one: `Some(Ok)` for a public page,
/// `Some(Err)` for one that points at a local or private network, `None`
/// when it is not a URL at all (pasted text, a subject).
fn parse_url(source: &str) -> Option<Result<ParsedUrl, ()>> {
    let source = source.trim().trim_end_matches(['.', ',', ';']);
    if source.is_empty() || source.chars().any(char::is_whitespace) {
        return None;
    }
    let lower = source.to_ascii_lowercase();
    let rest = if let Some(rest) = lower.strip_prefix("https://") {
        &source[source.len() - rest.len()..]
    } else if let Some(rest) = lower.strip_prefix("http://") {
        // The client is HTTPS only (ADR 0018); the same address over
        // HTTPS is what a browser would end up reading, and the reply
        // names the address actually fetched.
        &source[source.len() - rest.len()..]
    } else if lower.starts_with("www.") {
        source
    } else {
        return None;
    };
    let (authority, path) = match rest.find(['/', '?', '#']) {
        Some(at) => (&rest[..at], &rest[at..]),
        None => (rest, ""),
    };
    if authority.is_empty() || authority.contains('@') {
        return Some(Err(()));
    }
    let (host, port) = split_host_port(authority)?;
    if !public_host(host) {
        return Some(Err(()));
    }
    let host = host.to_ascii_lowercase();
    let shown = if host.contains(':') {
        format!("[{host}]")
    } else {
        host.clone()
    };
    let authority = match port {
        Some(443 | 80) | None => shown,
        Some(port) => format!("{shown}:{port}"),
    };
    let fetch = format!("https://{authority}{path}");
    Some(Ok(ParsedUrl {
        display: fetch.clone(),
        wiki: wiki_title(&host, path),
        fetch,
    }))
}

fn split_host_port(authority: &str) -> Option<(&str, Option<u16>)> {
    if let Some(rest) = authority.strip_prefix('[') {
        let (host, tail) = rest.split_once(']')?;
        let port = match tail.strip_prefix(':') {
            Some(port) => Some(port.parse().ok()?),
            None if tail.is_empty() => None,
            None => return None,
        };
        return Some((host, port));
    }
    match authority.rsplit_once(':') {
        Some((host, port)) if !port.is_empty() && port.bytes().all(|b| b.is_ascii_digit()) => {
            Some((host, Some(port.parse().ok()?)))
        }
        _ => Some((authority, None)),
    }
}

/// Whether a host is a public page's: not loopback, private, link-local
/// or reserved, and not a name that means one of those.
fn public_host(host: &str) -> bool {
    let host = host.trim_end_matches('.').to_ascii_lowercase();
    if host.is_empty()
        || host == "localhost"
        || [".localhost", ".local", ".internal"]
            .iter()
            .any(|suffix| host.ends_with(suffix))
        || host == "metadata.google.internal"
    {
        return false;
    }
    if let Ok(ip) = host.parse::<IpAddr>() {
        return match ip {
            IpAddr::V4(ip) => {
                !(ip.is_private()
                    || ip.is_loopback()
                    || ip.is_link_local()
                    || ip.is_multicast()
                    || ip.is_unspecified()
                    || ip.is_broadcast()
                    || ip.is_documentation())
            }
            IpAddr::V6(ip) => {
                let segments = ip.segments();
                !(ip.is_loopback()
                    || ip.is_multicast()
                    || ip.is_unspecified()
                    || segments[0] & 0xfe00 == 0xfc00 // unique local
                    || segments[0] & 0xffc0 == 0xfe80) // link local
            }
        };
    }
    // A name: labels of letters, digits and hyphens, with a dot in it, so
    // a bare intranet name is not fetched either.
    host.contains('.')
        && host.split('.').all(|label| {
            !label.is_empty()
                && label
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b == b'-')
        })
}

/// The language and title of a Wikipedia article address, when it is one.
fn wiki_title(host: &str, path: &str) -> Option<(Lang, String)> {
    let host = host.to_ascii_lowercase();
    let code = host.strip_suffix(".wikipedia.org")?;
    let lang = match code {
        "es" => Lang::Es,
        "en" => Lang::En,
        _ => return None,
    };
    let title = path.strip_prefix("/wiki/")?;
    let title = title.split(['?', '#']).next().unwrap_or(title);
    if title.is_empty() || title.contains(':') {
        return None;
    }
    Some((lang, percent_decode(title).replace('_', " ")))
}

/// Percent-decoding for a Wikipedia title in an address.
fn percent_decode(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut out: Vec<u8> = Vec::with_capacity(bytes.len());
    let mut at = 0;
    while at < bytes.len() {
        if bytes[at] == b'%'
            && at + 2 < bytes.len()
            && let Ok(value) = u8::from_str_radix(&text[at + 1..at + 3], 16)
        {
            out.push(value);
            at += 3;
        } else {
            out.push(bytes[at]);
            at += 1;
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

#[cfg(test)]
mod tests {
    use super::parse_url;

    #[test]
    fn urls_are_normalised_to_https() {
        let url = parse_url("http://www.example.org/noticia")
            .expect("a URL")
            .expect("public");
        assert_eq!(url.fetch, "https://www.example.org/noticia");
        let url = parse_url("www.example.org:443/noticia")
            .expect("a URL")
            .expect("public");
        assert_eq!(url.fetch, "https://www.example.org/noticia");
        assert!(parse_url("el comité se reunió el martes").is_none());
        assert!(parse_url("Marie Curie").is_none());
    }

    #[test]
    fn local_and_private_addresses_are_refused() {
        for source in [
            "https://localhost/admin",
            "https://127.0.0.1/admin",
            "https://192.168.1.1/",
            "https://10.0.0.5/panel",
            "https://169.254.169.254/latest/meta-data",
            "https://[::1]/",
            "https://nas.local/",
            "https://intranet/",
            "https://user:secret@example.org/",
        ] {
            assert!(
                matches!(parse_url(source), Some(Err(()))),
                "{source} must be refused"
            );
        }
    }

    #[test]
    fn a_wikipedia_address_names_its_article() {
        let url = parse_url("https://es.wikipedia.org/wiki/Marie_Curie")
            .expect("a URL")
            .expect("public");
        let (lang, title) = url.wiki.expect("a Wikipedia article");
        assert_eq!(lang, talos_core::Lang::Es);
        assert_eq!(title, "Marie Curie");
    }
}

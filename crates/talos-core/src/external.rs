//! Dynamic external skills (e.g. Dédalo MCP tools) matched by TF-IDF
//! cosine prototypes over the same feature extractor as the built-in
//! classifier (Option 1: zero retraining, deterministic, pure Rust).

use std::collections::BTreeMap;

use crate::Lang;
use crate::classifier::features::{self, FeatureConfig};
use crate::classifier::model::Model;
use crate::normalise::normalise;

/// Minimum cosine similarity against an external tool's prototypes to match.
pub const EXTERNAL_THRESHOLD: f64 = 0.34;
/// Minimum lead over the second-best external tool (when more than one exists).
pub const EXTERNAL_MARGIN: f64 = 0.08;
/// Default IDF for domain words not present in the built-in model vocabulary.
const UNSEEN_IDF: f64 = 5.0;

/// Metadata for one external tool discovered at run time.
#[derive(Debug, Clone, PartialEq, Eq)]
#[allow(
    clippy::struct_excessive_bools,
    reason = "one flag per optional argument a tool may declare"
)]
pub struct ExternalToolSpec {
    /// Tool name (e.g. `"google_news"`).
    pub name: String,
    /// Human-readable summary (without the `[talos]` metadata block).
    pub description: String,
    /// Optional category (e.g. `"news"`, `"domotica"`, `"games"`).
    pub category: Option<String>,
    /// Example phrases used to build TF-IDF prototypes.
    pub examples: Vec<String>,
    /// Whether the tool's JSON Schema declares a `query` argument.
    pub has_query: bool,
    /// Whether the tool's JSON Schema declares a `lang` argument.
    pub has_lang: bool,
    /// Whether the tool's JSON Schema declares a `text` argument: the user's
    /// message as written, for tools that read more than a topic from it.
    pub has_text: bool,
    /// Whether the tool's JSON Schema declares a `place` argument: the place
    /// the user told Talos about ("vivo en Valencia"), when there is one.
    pub has_place: bool,
}

/// The arguments of one external tool call. Each is sent only when the
/// tool declares it (`lang` always is).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CallArgs<'a> {
    /// The topic extracted from the message (`query`).
    pub query: Option<&'a str>,
    /// The turn's language (`lang`).
    pub lang: Lang,
    /// The user's message as written (`text`).
    pub text: Option<&'a str>,
    /// The user's place from their preferences (`place`).
    pub place: Option<&'a str>,
}

/// Transport-agnostic caller for external tools (implemented by the CLI/server
/// MCP client; `talos-core` stays free of HTTP dependencies).
pub trait ExternalCaller: Send + Sync {
    /// Calls `tool` with `args`, returning the rendered text answer or an
    /// error message.
    ///
    /// # Errors
    ///
    /// Transport failure, timeout, or tool error (`isError: true`).
    fn call(&self, tool: &str, args: CallArgs<'_>) -> Result<String, String>;
}

/// Parses an optional `[talos]` metadata block embedded in an MCP tool's
/// `description`:
///
/// ```text
/// Short description.
/// [talos]
/// category = news
/// examples.es = qué noticias hay hoy | últimas noticias
/// examples.en = latest news | top headlines
/// ```
///
/// Returns `(clean_description, category, examples)`.
#[must_use]
pub fn parse_talos_description(raw: &str) -> (String, Option<String>, Vec<String>) {
    let mut summary_lines = Vec::new();
    let mut category = None;
    let mut examples = Vec::new();
    let mut in_block = false;
    for line in raw.lines() {
        let trimmed = line.trim();
        if trimmed == "[talos]" {
            in_block = true;
            continue;
        }
        if !in_block {
            if !trimmed.is_empty() {
                summary_lines.push(trimmed);
            }
            continue;
        }
        let Some((key, val)) = trimmed.split_once('=') else {
            continue;
        };
        let key = key.trim();
        let val = val.trim();
        if key == "category" && !val.is_empty() {
            category = Some(val.to_owned());
        } else if key == "examples" || key.starts_with("examples.") {
            for phrase in val.split('|') {
                let p = phrase.trim();
                if !p.is_empty() {
                    examples.push(p.to_owned());
                }
            }
        }
    }
    let clean = summary_lines.join(" ");
    if examples.is_empty() && !clean.is_empty() {
        examples.push(clean.clone());
    }
    (clean, category, examples)
}

/// A sparse, L2-normalised TF-IDF vector.
type SparseVec = Vec<(String, f64)>;

fn vectorise(folded: &str, model: Option<&Model>) -> SparseVec {
    let feats = features::extract(folded, FeatureConfig::default());
    let mut vec: Vec<(String, f64)> = Vec::with_capacity(feats.len());
    let mut norm_sq = 0.0f64;
    for (feat, count) in feats {
        let idf = model
            .and_then(|m| m.idf_of(feat.as_bytes()))
            .unwrap_or(UNSEEN_IDF);
        let v = f64::from(count) * idf;
        norm_sq += v * v;
        vec.push((feat, v));
    }
    let norm = norm_sq.sqrt();
    if norm > 0.0 {
        for (_, v) in &mut vec {
            *v /= norm;
        }
    }
    vec
}

fn cosine(a: &[(String, f64)], b: &[(String, f64)]) -> f64 {
    let (mut i, mut j) = (0usize, 0usize);
    let mut dot = 0.0f64;
    while i < a.len() && j < b.len() {
        match a[i].0.cmp(&b[j].0) {
            std::cmp::Ordering::Less => i += 1,
            std::cmp::Ordering::Greater => j += 1,
            std::cmp::Ordering::Equal => {
                dot += a[i].1 * b[j].1;
                i += 1;
                j += 1;
            }
        }
    }
    dot
}

/// Match result against an external tool.
#[derive(Debug, Clone)]
pub struct ExternalMatch<'a> {
    /// Matched tool spec.
    pub spec: &'a ExternalToolSpec,
    /// Best cosine similarity against its prototypes.
    pub similarity: f64,
}

/// Runtime registry of external tools with precomputed TF-IDF prototypes.
pub struct ExternalRegistry {
    tools: Vec<(ExternalToolSpec, Vec<SparseVec>)>,
    caller: Box<dyn ExternalCaller>,
}

impl ExternalRegistry {
    /// Builds the registry, vectorising every tool's example phrases once.
    #[must_use]
    pub fn new(
        specs: Vec<ExternalToolSpec>,
        model: Option<&Model>,
        caller: Box<dyn ExternalCaller>,
    ) -> Self {
        let tools = specs
            .into_iter()
            .map(|spec| {
                let protos: Vec<SparseVec> = spec
                    .examples
                    .iter()
                    .map(|ex| vectorise(&normalise(ex).folded, model))
                    .filter(|v| !v.is_empty())
                    .collect();
                (spec, protos)
            })
            .collect();
        Self { tools, caller }
    }

    /// Finds the best matching external tool for a match-form message, if its
    /// prototype similarity passes threshold and margin.
    #[must_use]
    pub fn match_text(&self, folded: &str, model: Option<&Model>) -> Option<ExternalMatch<'_>> {
        if self.tools.is_empty() {
            return None;
        }
        let q = vectorise(folded, model);
        if q.is_empty() {
            return None;
        }
        let mut scores: Vec<(usize, f64)> = self
            .tools
            .iter()
            .enumerate()
            .map(|(idx, (_, protos))| {
                let best = protos.iter().map(|p| cosine(&q, p)).fold(0.0f64, f64::max);
                (idx, best)
            })
            .collect();
        scores.sort_by(|a, b| b.1.total_cmp(&a.1));
        let (best_idx, best_sim) = scores[0];
        let second_sim = scores.get(1).map_or(0.0, |(_, s)| *s);
        if best_sim >= EXTERNAL_THRESHOLD && (best_sim - second_sim) >= EXTERNAL_MARGIN {
            Some(ExternalMatch {
                spec: &self.tools[best_idx].0,
                similarity: best_sim,
            })
        } else {
            None
        }
    }

    /// Invokes a matched external tool.
    ///
    /// # Errors
    ///
    /// Propagates the caller's error.
    pub fn call(&self, tool: &str, args: CallArgs<'_>) -> Result<String, String> {
        self.caller.call(tool, args)
    }

    /// Registered tool specs (for diagnostics / `skills list`).
    #[must_use]
    pub fn specs(&self) -> Vec<&ExternalToolSpec> {
        self.tools.iter().map(|(s, _)| s).collect()
    }
}

/// Extracts a topic query from a user's message for tools that take a `query`
/// argument (e.g. `"noticias sobre inteligencia artificial"` → `"inteligencia
/// artificial"`, `"qué noticias hay hoy"` → `""`).
#[must_use]
pub fn extract_query(original: &str, folded: &str, lang: Lang) -> String {
    let markers: &[&str] = match lang {
        Lang::Es => &[" acerca de ", " sobre ", " del ", " de "],
        Lang::En => &[" regarding ", " about ", " on ", " for "],
    };
    let tail_words: &[&str] = match lang {
        Lang::Es => &["hoy", "ahora", "recientes", "por favor", "porfa"],
        Lang::En => &["today", "now", "recently", "please"],
    };
    // Map byte positions conservatively: if folded and original have same char
    // count we slice original to keep user spelling, else fall back to folded.
    let mut best_after: Option<&str> = None;
    for &marker in markers {
        if let Some(pos) = folded.find(marker) {
            let after_folded = folded[pos + marker.len()..].trim();
            if after_folded.is_empty() {
                continue;
            }
            // Ignore generic temporal/world phrases that mean "top headlines".
            if matches!(
                after_folded.trim_end_matches(&['?', '!', '.'][..]),
                "hoy" | "el mundo" | "el mundo hoy" | "ultima hora" | "today" | "the world"
            ) {
                continue;
            }
            // Slice original at matching char offset when aligned.
            let char_idx = folded[..pos + marker.len()].chars().count();
            let orig_slice = original
                .char_indices()
                .nth(char_idx)
                .map_or(after_folded, |(b, _)| &original[b..]);
            best_after = Some(orig_slice);
            break;
        }
    }
    let Some(raw) = best_after else {
        return String::new();
    };
    let mut q = raw
        .trim()
        .trim_end_matches(&['?', '!', '.', ',', ';', ':'][..])
        .trim()
        .to_owned();
    for &tw in tail_words {
        let lower = q.to_lowercase();
        if let Some(stripped) = lower.strip_suffix(&format!(" {tw}")) {
            q.truncate(stripped.len());
            q = q.trim().to_owned();
        }
    }
    let _ = BTreeMap::<String, String>::new();
    q
}

#[cfg(test)]
mod tests {
    use super::*;

    struct DummyCaller;
    impl ExternalCaller for DummyCaller {
        fn call(&self, tool: &str, args: CallArgs<'_>) -> Result<String, String> {
            Ok(format!("{tool}:{}:{}", args.lang, args.query.unwrap_or("")))
        }
    }

    #[test]
    fn parses_talos_metadata_block() {
        let raw = "Busca noticias.\n[talos]\ncategory = news\nexamples.es = noticias de hoy | titulares\nexamples.en = latest news";
        let (desc, cat, ex) = parse_talos_description(raw);
        assert_eq!(desc, "Busca noticias.");
        assert_eq!(cat.as_deref(), Some("news"));
        assert_eq!(ex, vec!["noticias de hoy", "titulares", "latest news"]);
    }

    #[test]
    fn prototype_matcher_recognises_paraphrases_and_rejects_unrelated() {
        let spec = ExternalToolSpec {
            name: "google_news".to_owned(),
            description: "Busca noticias".to_owned(),
            category: Some("news".to_owned()),
            examples: vec![
                "qué noticias hay hoy".to_owned(),
                "noticias sobre inteligencia artificial".to_owned(),
                "busca noticias de tecnología".to_owned(),
                "latest news about technology".to_owned(),
            ],
            has_query: true,
            has_lang: true,
            has_text: false,
            has_place: false,
        };
        let reg = ExternalRegistry::new(vec![spec], None, Box::new(DummyCaller));
        let hit = reg.match_text(&normalise("dime noticias sobre ciencia").folded, None);
        assert!(hit.is_some());
        assert_eq!(hit.unwrap().spec.name, "google_news");
        assert!(
            reg.match_text(&normalise("escríbeme un poema").folded, None)
                .is_none()
        );
    }

    #[test]
    fn extracts_topic_query_cleanly() {
        assert_eq!(
            extract_query(
                "dime las últimas noticias sobre inteligencia artificial?",
                "dime las ultimas noticias sobre inteligencia artificial?",
                Lang::Es
            ),
            "inteligencia artificial"
        );
        assert_eq!(
            extract_query("qué noticias hay hoy?", "que noticias hay hoy?", Lang::Es),
            ""
        );
    }
}

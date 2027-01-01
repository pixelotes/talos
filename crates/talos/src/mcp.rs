//! Minimal stateless MCP HTTP client (JSON-RPC 2.0 over HTTP POST, as spoken
//! by Dédalo's `/mcp` endpoint) behind the `net` feature. Reuses `ureq` and
//! `serde_json` with zero additional dependencies.

use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use serde_json::{Value as Json, json};
use talos_core::external::{CallArgs, ExternalCaller, ExternalToolSpec, parse_talos_description};

/// Total timeout for an MCP call.
const TIMEOUT: Duration = Duration::from_secs(15);

/// Stateless HTTP MCP client.
#[derive(Debug)]
pub struct McpClient {
    agent: ureq::Agent,
    url: String,
    token: Option<String>,
    next_id: AtomicU64,
}

impl McpClient {
    /// Connects to an MCP HTTP endpoint and fetches its tools via `tools/list`.
    ///
    /// # Errors
    ///
    /// HTTP error, invalid JSON-RPC payload, or malformed tool list.
    pub fn connect(
        url: impl Into<String>,
        token: Option<String>,
    ) -> Result<(Vec<ExternalToolSpec>, Self), String> {
        let agent: ureq::Agent = ureq::Agent::config_builder()
            .timeout_global(Some(TIMEOUT))
            .build()
            .into();
        let client = Self {
            agent,
            url: url.into(),
            token,
            next_id: AtomicU64::new(1),
        };
        let result = client.rpc("tools/list", &json!({}))?;
        let tools = result
            .get("tools")
            .and_then(Json::as_array)
            .ok_or_else(|| "MCP tools/list returned no `tools` array".to_owned())?;
        let specs = tools.iter().filter_map(tool_spec).collect();
        Ok((specs, client))
    }

    fn rpc(&self, method: &str, params: &Json) -> Result<Json, String> {
        let id = self.next_id.fetch_add(1, Ordering::Relaxed);
        let body = json!({
            "jsonrpc": "2.0",
            "id": id,
            "method": method,
            "params": params,
        });
        let mut req = self
            .agent
            .post(&self.url)
            .header("Content-Type", "application/json");
        if let Some(tok) = &self.token {
            req = req.header("Authorization", &format!("Bearer {tok}"));
        }
        let body_str = serde_json::to_string(&body).map_err(|e| e.to_string())?;
        let mut resp = req
            .send(&body_str)
            .map_err(|e| format!("MCP {method} HTTP error: {e}"))?;
        let text = resp
            .body_mut()
            .read_to_string()
            .map_err(|e| format!("MCP {method} read error: {e}"))?;
        let parsed: Json =
            serde_json::from_str(&text).map_err(|e| format!("MCP {method} invalid JSON: {e}"))?;
        if let Some(err) = parsed.get("error") {
            return Err(format!("MCP {method} error: {err}"));
        }
        parsed
            .get("result")
            .cloned()
            .ok_or_else(|| format!("MCP {method} missing `result`"))
    }
}

/// Reads one entry of `tools/list` as an external tool.
///
/// Talos's routing data (a category and example phrases) is read from
/// `_meta.talos`, where MCP lets a server attach data that clients do not show
/// a model:
///
/// ```json
/// "_meta": {"talos": {"category": "news",
///                     "examples": {"es": ["qué noticias hay hoy"],
///                                  "en": ["latest news"]}}}
/// ```
///
/// `examples` may also be a flat list. A `[talos]` block at the end of the
/// `description` (`docs/EXTERNAL_SKILLS.md`, for servers such as Dédalo that
/// only set a description) is still read; where both say something,
/// `_meta.talos` wins. `None` for an entry without a name.
fn tool_spec(t: &Json) -> Option<ExternalToolSpec> {
    let name = t.get("name").and_then(Json::as_str)?;
    let raw_desc = t
        .get("description")
        .and_then(Json::as_str)
        .unwrap_or_default();
    let (description, mut category, mut examples) = parse_talos_description(raw_desc);
    if let Some(meta) = t.get("_meta").and_then(|m| m.get("talos")) {
        if let Some(c) = meta
            .get("category")
            .and_then(Json::as_str)
            .map(str::trim)
            .filter(|c| !c.is_empty())
        {
            category = Some(c.to_owned());
        }
        let mut from_meta = Vec::new();
        match meta.get("examples") {
            Some(Json::Object(by_lang)) => {
                for list in by_lang.values() {
                    push_phrases(&mut from_meta, list);
                }
            }
            Some(list) => push_phrases(&mut from_meta, list),
            None => {}
        }
        if !from_meta.is_empty() {
            examples = from_meta;
        }
    }
    let props = t
        .get("inputSchema")
        .and_then(|s| s.get("properties"))
        .and_then(Json::as_object);
    let has = |key: &str| props.is_some_and(|p| p.contains_key(key));
    Some(ExternalToolSpec {
        name: name.to_owned(),
        description,
        category,
        examples,
        has_query: has("query"),
        has_lang: has("lang"),
        has_text: has("text"),
        has_place: has("place"),
    })
}

/// Keeps the tools that `list` selects and returns the names in it that the
/// server does not have. Names are separated by commas: a plain name keeps only
/// the tools named, `-name` leaves one out, and a blank list keeps every tool.
/// A tool left out gets no prototypes, so it cannot win or blur a match.
pub fn select_tools(specs: &mut Vec<ExternalToolSpec>, list: &str) -> Vec<String> {
    let (out, only): (Vec<&str>, Vec<&str>) = list
        .split(',')
        .map(str::trim)
        .filter(|name| !name.is_empty())
        .partition(|name| name.starts_with('-'));
    let out: Vec<&str> = out.iter().map(|name| name[1..].trim()).collect();
    let unknown = only
        .iter()
        .chain(&out)
        .filter(|name| !specs.iter().any(|spec| spec.name == **name))
        .map(|name| (*name).to_owned())
        .collect();
    specs.retain(|spec| {
        let name = spec.name.as_str();
        (only.is_empty() || only.contains(&name)) && !out.contains(&name)
    });
    unknown
}

/// Appends the non-blank strings of a JSON list to `out`, trimmed.
fn push_phrases(out: &mut Vec<String>, list: &Json) {
    for phrase in list
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Json::as_str)
    {
        let p = phrase.trim();
        if !p.is_empty() {
            out.push(p.to_owned());
        }
    }
}

impl ExternalCaller for McpClient {
    fn call(&self, tool: &str, call: CallArgs<'_>) -> Result<String, String> {
        let mut args = serde_json::Map::new();
        for (key, value) in [
            ("query", call.query),
            ("text", call.text),
            ("place", call.place),
        ] {
            if let Some(v) = value {
                args.insert(key.to_owned(), Json::String(v.to_owned()));
            }
        }
        args.insert("lang".to_owned(), Json::String(call.lang.to_string()));
        let result = self.rpc(
            "tools/call",
            &json!({
                "name": tool,
                "arguments": Json::Object(args),
            }),
        )?;
        let text = result
            .get("content")
            .and_then(Json::as_array)
            .and_then(|arr| arr.first())
            .and_then(|item| item.get("text"))
            .and_then(Json::as_str)
            .unwrap_or_default()
            .to_owned();
        if result
            .get("isError")
            .and_then(Json::as_bool)
            .unwrap_or(false)
        {
            return Err(if text.is_empty() {
                "tool returned isError".to_owned()
            } else {
                text
            });
        }
        Ok(text)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The tools left from `a`, `b` and `c`, and the unknown names.
    fn selected(list: &str) -> (Vec<String>, Vec<String>) {
        let mut specs: Vec<_> = ["a", "b", "c"]
            .iter()
            .filter_map(|name| tool_spec(&json!({ "name": name })))
            .collect();
        let unknown = select_tools(&mut specs, list);
        (specs.into_iter().map(|spec| spec.name).collect(), unknown)
    }

    #[test]
    fn a_blank_list_keeps_every_tool() {
        for list in ["", " ", ",, "] {
            assert_eq!(selected(list).0, ["a", "b", "c"]);
        }
    }

    #[test]
    fn plain_names_keep_only_those_tools() {
        assert_eq!(selected("c, a").0, ["a", "c"]);
    }

    #[test]
    fn a_dash_leaves_a_tool_out() {
        assert_eq!(selected("-b").0, ["a", "c"]);
        assert_eq!(selected("a,b,-b").0, ["a"]);
    }

    #[test]
    fn names_the_server_lacks_are_reported() {
        let (kept, unknown) = selected("a,nope,-nada");
        assert_eq!(kept, ["a"]);
        assert_eq!(unknown, ["nope", "nada"]);
        // A typo must not open the door to every tool.
        assert_eq!(selected("nope").0, Vec::<String>::new());
    }

    #[test]
    fn reads_routing_data_from_meta() {
        let spec = tool_spec(&json!({
            "name": "news",
            "description": "Titulares de actualidad.",
            "inputSchema": {"type": "object", "properties": {"query": {}, "lang": {}}},
            "_meta": {"talos": {
                "category": "news",
                "examples": {"es": ["qué noticias hay hoy", " "], "en": ["latest news"]}
            }}
        }))
        .unwrap();
        assert_eq!(spec.description, "Titulares de actualidad.");
        assert_eq!(spec.category.as_deref(), Some("news"));
        // Languages come in key order; the prototypes do not depend on it.
        let mut examples = spec.examples.clone();
        examples.sort();
        assert_eq!(examples, ["latest news", "qué noticias hay hoy"]);
        assert!(spec.has_query && spec.has_lang && !spec.has_text && !spec.has_place);
    }

    #[test]
    fn meta_examples_may_be_a_flat_list() {
        let spec = tool_spec(&json!({
            "name": "t",
            "_meta": {"talos": {"examples": ["uno", "dos"]}}
        }))
        .unwrap();
        assert_eq!(spec.examples, ["uno", "dos"]);
        assert_eq!(spec.category, None);
    }

    #[test]
    fn meta_wins_over_a_description_block() {
        let spec = tool_spec(&json!({
            "name": "t",
            "description": "Busca.\n[talos]\ncategory = old\nexamples.es = viejo",
            "_meta": {"talos": {"category": "search", "examples": {"es": ["nuevo"]}}}
        }))
        .unwrap();
        assert_eq!(spec.description, "Busca.");
        assert_eq!(spec.category.as_deref(), Some("search"));
        assert_eq!(spec.examples, ["nuevo"]);
    }

    #[test]
    fn category_only_meta_keeps_the_description_as_prototype() {
        let spec = tool_spec(&json!({
            "name": "calculate",
            "description": "Calcula expresiones.",
            "_meta": {"talos": {"category": "calc"}}
        }))
        .unwrap();
        assert_eq!(spec.category.as_deref(), Some("calc"));
        assert_eq!(spec.examples, ["Calcula expresiones."]);
    }

    #[test]
    fn a_description_block_alone_still_works() {
        let spec = tool_spec(&json!({
            "name": "news",
            "description": "Noticias.\n[talos]\ncategory = news\nexamples.es = titulares de hoy"
        }))
        .unwrap();
        assert_eq!(spec.category.as_deref(), Some("news"));
        assert_eq!(spec.examples, ["titulares de hoy"]);
    }

    #[test]
    fn an_entry_without_a_name_is_skipped() {
        assert!(tool_spec(&json!({"description": "x"})).is_none());
    }
}

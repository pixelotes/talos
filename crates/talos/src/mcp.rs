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
        let mut specs = Vec::with_capacity(tools.len());
        for t in tools {
            let Some(name) = t.get("name").and_then(Json::as_str) else {
                continue;
            };
            let raw_desc = t
                .get("description")
                .and_then(Json::as_str)
                .unwrap_or_default();
            let (description, category, examples) = parse_talos_description(raw_desc);
            let props = t
                .get("inputSchema")
                .and_then(|s| s.get("properties"))
                .and_then(Json::as_object);
            let has_query = props.is_some_and(|p| p.contains_key("query"));
            let has_lang = props.is_some_and(|p| p.contains_key("lang"));
            let has_text = props.is_some_and(|p| p.contains_key("text"));
            let has_place = props.is_some_and(|p| p.contains_key("place"));
            specs.push(ExternalToolSpec {
                name: name.to_owned(),
                description,
                category,
                examples,
                has_query,
                has_lang,
                has_text,
                has_place,
            });
        }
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

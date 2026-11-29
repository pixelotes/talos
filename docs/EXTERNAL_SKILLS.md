# External skills via MCP

Talos can attach external skills at run time from any stateless HTTP **Model Context Protocol (MCP)** server — such as [Dédalo](https://github.com/pixelotes/dedalo) (`origin/mcp-server-flows-as-tools` at `/mcp`) — without retraining the embedded intent model or adding runtime ML dependencies.

## How it works

1. **Discovery on start-up**: when `--mcp <URL>` (or `TALOS_MCP_URL`) is set, Talos calls `tools/list` over HTTP POST (JSON-RPC 2.0, with `Authorization: Bearer <token>` if `--mcp-token` / `TALOS_MCP_TOKEN` is set).
2. **TF-IDF prototype matching**: for each tool, Talos parses its example phrases and builds L2-normalised TF-IDF vectors using the exact same feature extractor (`classifier::features::extract`) and IDF table as `models/intent.model` (unseen domain words get a high default IDF).
3. **Fallback routing**: built-in rules and confident built-in intents always run first. When no built-in rule or intent matches cleanly, Talos compares the message against every external tool's prototypes by cosine similarity (`>= 0.34`, lead `>= 0.08`).
4. **Execution**: on a match (`mcp.<tool_name>`), Talos extracts an optional `query` (e.g. text after *"sobre"*, *"de"*, *"about"*, *"on"*) and passes `lang` (`es`/`en`) to `tools/call` — plus the message as written (`text`) and the user's place (`place`) to tools that declare them — returning the tool's text response directly.

## Declaring a tool for Talos (e.g. in Dédalo)

In Dédalo, create a flow starting with `input.mcp` and ending with `output.return`. Add an optional `[talos]` metadata block at the end of the tool's `description` to declare its category and bilingual example phrases separated by `|`:

```text
Busca noticias recientes en Google News RSS por tema o titulares de hoy.
[talos]
category = news
examples.es = qué noticias hay hoy | dime las últimas noticias | noticias sobre inteligencia artificial | busca noticias de tecnología | titulares de hoy
examples.en = what is in the news today | latest news | news about artificial intelligence | search news on technology | top headlines today
```

### Supported parameters (`inputSchema`)

| Parameter | Type | Behaviour in Talos |
|---|---|---|
| `query` | `string` (optional) | Extracted automatically from the user message after topic markers (`sobre`, `de`, `about`, `on`, …); empty string for general requests (*"qué noticias hay hoy"*). |
| `lang` | `string` (`es` \| `en`, optional) | Set to the conversation's detected language (`es` or `en`). |
| `text` | `string` (optional) | The user's message as written, for tools that read more than a topic from it (a day, a city after *"en"*). |
| `place` | `string` (optional) | The place the user told Talos about (*"vivo en Valencia"*), from their preferences; left out when there is none. |

Tools without a `[talos]` block still work (Talos falls back to the plain `description` as a single prototype), but providing 8–15 varied example phrases per language gives much better recall.

## Running Talos with an MCP server

Start Dédalo with an MCP token:

```sh
DEDALO_MCP_TOKEN=talos-dev-token DEDALO_HOST=127.0.0.1 DEDALO_PORT=8080 ./run.sh --headless
```

Then connect Talos via CLI flags or environment variables:

```sh
# Interactive chat
./target/debug/talos --mcp http://127.0.0.1:8080/mcp --mcp-token talos-dev-token chat

# Single question
./target/debug/talos --mcp http://127.0.0.1:8080/mcp --mcp-token talos-dev-token \
  ask "dime las últimas noticias sobre inteligencia artificial"

# Inspect matching and cosine similarity stage by stage
./target/debug/talos --mcp http://127.0.0.1:8080/mcp --mcp-token talos-dev-token \
  explain "latest news about space"
```

Or with environment variables (`chat`, `ask`, `explain`, `serve`):

```sh
export TALOS_MCP_URL=http://127.0.0.1:8080/mcp
export TALOS_MCP_TOKEN=talos-dev-token
./target/debug/talos chat
```

## Tips for writing good external skills

- **Keep examples varied and bilingual**: include both short phrases (*"titulares de hoy"*) and topic-bearing phrases (*"noticias sobre ciencia"*).
- **Avoid colliding with built-in skills**: built-in rules and confident built-in intents take precedence, so external skills work best for new domains (news, home automation, games, custom APIs).
- **Zero cost when off**: without `--mcp` / `TALOS_MCP_URL`, Talos opens no connection and allocates no prototype vectors.

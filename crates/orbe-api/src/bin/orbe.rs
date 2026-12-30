//! `orbe` CLI — the same module contract as UI and REST (T46, C18).
//!
//! Every verb maps 1:1 to a REST endpoint under `/api/v1/{inventory,assistant}`;
//! `--json` prints the raw response for agents, otherwise a dense human line.
//! `ORBE_URL` selects the server (default `http://localhost:8080`).

#[cfg(feature = "server")]
mod tui;

#[cfg(feature = "server")]
mod cli {
    use std::time::{SystemTime, UNIX_EPOCH};

    use serde_json::{json, Value};

    const DEFAULT_URL: &str = "http://localhost:8080";

    pub enum Cmd {
        Products {
            q: Option<String>,
        },
        Alerts,
        Adjust {
            product: String,
            kind: String,
            qty: i32,
            reason: String,
            dry_run: bool,
            actor: String,
        },
        Undo {
            receipt: String,
            reason: String,
            actor: String,
        },
        Tasks,
        TaskSubmit {
            title: String,
            kind: String,
            estimated: u32,
            approval: bool,
        },
        Dirty,
        Context {
            route: String,
        },
        Decide {
            prompt: String,
            options: Vec<String>,
        },
        Schema,
        Mcp,
        Tui,
        Backup,
        Restore {
            file: String,
        },
        Help,
    }

    pub(crate) fn parse(args: &[String]) -> Result<(Cmd, bool), String> {
        let mut json_out = false;
        let rest: Vec<String> = args
            .iter()
            .filter(|a| {
                if a.as_str() == "--json" {
                    json_out = true;
                    false
                } else {
                    true
                }
            })
            .cloned()
            .collect();
        let body = match rest.as_slice() {
            [] => Cmd::Help,
            [c] if c == "help" || c == "-h" || c == "--help" => Cmd::Help,
            [c] if c == "products" => Cmd::Products { q: None },
            [c, q] if c == "products" => Cmd::Products { q: Some(q.clone()) },
            [c] if c == "alerts" => Cmd::Alerts,
            [c] if c == "dirty" => Cmd::Dirty,
            [c] if c == "tasks" => Cmd::Tasks,
            [c] if c == "schema" => Cmd::Schema,
            [c] if c == "mcp" => Cmd::Mcp,
            [c] if c == "tui" => Cmd::Tui,
            [c] if c == "backup" => Cmd::Backup,
            [c, file] if c == "restore" => Cmd::Restore { file: file.clone() },
            [c, tail @ ..] if c == "adjust" => {
                let mut product = None;
                let mut kind = None;
                let mut qty = None;
                let mut reason = "cli".to_string();
                let mut dry_run = false;
                let mut actor = "cli".to_string();
                let mut i = 0;
                while i < tail.len() {
                    match tail[i].as_str() {
                        "--dry-run" => {
                            dry_run = true;
                            i += 1;
                        }
                        "--actor" => {
                            actor = tail.get(i + 1).cloned().ok_or("--actor needs a value")?;
                            i += 2;
                        }
                        "--reason" => {
                            reason = tail.get(i + 1).cloned().ok_or("--reason needs a value")?;
                            i += 2;
                        }
                        v if product.is_none() => {
                            product = Some(v.to_string());
                            i += 1;
                        }
                        v if kind.is_none() => {
                            kind = Some(v.to_string());
                            i += 1;
                        }
                        v if qty.is_none() => {
                            qty = Some(v.parse::<i32>().map_err(|_| "bad qty")?);
                            i += 1;
                        }
                        other => return Err(format!("unexpected arg `{other}`")),
                    }
                }
                Cmd::Adjust {
                    product: product.ok_or("adjust needs <product> <in|out|adjust> <qty>")?,
                    kind: kind.ok_or("adjust needs <kind>")?,
                    qty: qty.ok_or("adjust needs <qty>")?,
                    reason,
                    dry_run,
                    actor,
                }
            }
            [c, receipt, tail @ ..] if c == "undo" => {
                let mut actor = "cli".to_string();
                let mut reason = "cli undo".to_string();
                let mut i = 0;
                while i < tail.len() {
                    match tail[i].as_str() {
                        "--actor" => {
                            actor = tail.get(i + 1).cloned().ok_or("--actor needs a value")?;
                            i += 2;
                        }
                        "--reason" => {
                            reason = tail.get(i + 1).cloned().ok_or("--reason needs a value")?;
                            i += 2;
                        }
                        other => return Err(format!("unexpected arg `{other}`")),
                    }
                }
                Cmd::Undo {
                    receipt: receipt.clone(),
                    reason,
                    actor,
                }
            }
            [c, title, tail @ ..] if c == "task" => {
                let mut kind = "simple".to_string();
                let mut estimated = 1u32;
                let mut approval = false;
                let mut i = 0;
                while i < tail.len() {
                    match tail[i].as_str() {
                        "--kind" => {
                            kind = tail.get(i + 1).cloned().ok_or("--kind needs a value")?;
                            i += 2;
                        }
                        "--estimated" => {
                            estimated = tail
                                .get(i + 1)
                                .ok_or("--estimated needs a value")?
                                .parse()
                                .map_err(|_| "bad --estimated")?;
                            i += 2;
                        }
                        "--approval" => {
                            approval = true;
                            i += 1;
                        }
                        other => return Err(format!("unexpected arg `{other}`")),
                    }
                }
                Cmd::TaskSubmit {
                    title: title.clone(),
                    kind,
                    estimated,
                    approval,
                }
            }
            [c, tail @ ..] if c == "context" => {
                let route = tail
                    .iter()
                    .position(|a| a == "--route")
                    .and_then(|i| tail.get(i + 1).cloned())
                    .unwrap_or_else(|| "/inventory".to_string());
                Cmd::Context { route }
            }
            [c, prompt, options @ ..] if c == "ask" => {
                let opts: Vec<String> = options.to_vec();
                if opts.is_empty() {
                    return Err("ask needs <prompt> <option>...".into());
                }
                Cmd::Decide {
                    prompt: prompt.clone(),
                    options: opts,
                }
            }
            [other, ..] => return Err(format!("unknown command `{other}` (try `orbe help`)")),
        };
        Ok((body, json_out))
    }

    fn base() -> String {
        std::env::var("ORBE_URL").unwrap_or_else(|_| DEFAULT_URL.to_string())
    }

    fn key() -> String {
        let ms = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_millis())
            .unwrap_or(0);
        format!("cli-{ms:x}-{}", std::process::id())
    }

    const HELP: &str = "\
orbe — CLI over the Orbe module contract (same ops as UI/API)
  orbe products [q] [--json]          GET  /api/v1/inventory/products
  orbe alerts [--json]                GET  /api/v1/inventory/alerts
  orbe adjust <product> <kind> <qty> [--reason R] [--dry-run] [--actor A] [--json]
  orbe undo <receipt-id> [--reason R] [--actor A] [--json]
  orbe tasks [--json]                 GET  /api/v1/assistant/tasks
  orbe task <title> [--kind simple|planned] [--estimated N] [--approval] [--json]
  orbe dirty [--json]                 GET  /api/v1/assistant/dirty-data
  orbe context [--route PATH] [--json]
  orbe ask <prompt> <option>... [--json]
  orbe schema [--json]                machine-readable contract (entities, tools, REST)
  orbe mcp                            MCP server over stdio (JSON-RPC 2.0, tools)
  orbe tui                            ratatui TUI: filter, preview, batch adjust, palette
  orbe backup [--json]                GET  /api/v1/admin/backup (portable envelope)
  orbe restore <file> [--json]        POST /api/v1/admin/restore (replace from backup)
Environment: ORBE_URL (default http://localhost:8080)";

    pub(crate) async fn request(
        method: &str,
        path: &str,
        body: Option<Value>,
    ) -> Result<Value, String> {
        let client = reqwest::Client::new();
        let url = format!("{}{}", base(), path);
        let mut rb = match method {
            "GET" => client.get(&url),
            "POST" => client.post(&url),
            _ => return Err(format!("bad method {method}")),
        };
        // Minimal test auth: same password as the server (`ORBE_PASSWORD`, 123).
        let pw = std::env::var("ORBE_PASSWORD").unwrap_or_else(|_| "123".to_string());
        rb = rb.header("x-orbe-password", pw);
        if let Some(b) = body {
            rb = rb.json(&b);
        }
        let resp = rb.send().await.map_err(|e| e.to_string())?;
        let status = resp.status();
        let text = resp.text().await.map_err(|e| e.to_string())?;
        if !status.is_success() {
            return Err(format!("HTTP {status}: {text}"));
        }
        if text.trim().is_empty() {
            return Ok(Value::Null);
        }
        serde_json::from_str(&text).map_err(|e| format!("bad json: {e}"))
    }

    const PROTOCOL_VERSION: &str = "2024-11-05";

    /// MCP tool definitions (also embedded in `orbe schema --json`).
    fn tools_schema() -> Vec<Value> {
        vec![
            json!({
                "name": "list_products",
                "description": "List inventory products (optional SKU/name/category query).",
                "inputSchema": {"type":"object","properties":{"q":{"type":"string","description":"Search query"}}}
            }),
            json!({
                "name": "alerts",
                "description": "Products at or below their minimum stock.",
                "inputSchema": {"type":"object","properties":{}}
            }),
            json!({
                "name": "dirty_data",
                "description": "Dirty-data proposals (duplicate SKU, near-duplicate, typo, mixed units, absurd price).",
                "inputSchema": {"type":"object","properties":{}}
            }),
            json!({
                "name": "list_tasks",
                "description": "Assistant task queue (state is derived by the harness).",
                "inputSchema": {"type":"object","properties":{}}
            }),
            json!({
                "name": "adjust_stock",
                "description": "Adjust stock through the harness (lease, idempotency, receipt, undo). Use dry_run to preview.",
                "inputSchema": {
                    "type":"object",
                    "properties": {
                        "product_id": {"type":"string"},
                        "kind": {"type":"string","enum":["in","out","adjust"]},
                        "qty": {"type":"integer"},
                        "reason": {"type":"string"},
                        "actor": {"type":"string","default":"mcp"},
                        "dry_run": {"type":"boolean","default":false}
                    },
                    "required": ["product_id","kind","qty"]
                }
            }),
            json!({
                "name": "undo_receipt",
                "description": "Undo a stock adjustment by receipt id.",
                "inputSchema": {
                    "type":"object",
                    "properties": {
                        "receipt": {"type":"string"},
                        "reason": {"type":"string"},
                        "actor": {"type":"string","default":"mcp"}
                    },
                    "required": ["receipt"]
                }
            }),
            json!({
                "name": "submit_task",
                "description": "Submit a task to the assistant queue.",
                "inputSchema": {
                    "type":"object",
                    "properties": {
                        "title": {"type":"string"},
                        "kind": {"type":"string","enum":["simple","planned"],"default":"simple"},
                        "estimated_secs": {"type":"integer","default":1},
                        "requires_approval": {"type":"boolean","default":false}
                    },
                    "required": ["title"]
                }
            }),
            json!({
                "name": "capture_context",
                "description": "Capture the app-state snapshot (D14) for a route.",
                "inputSchema": {
                    "type":"object",
                    "properties": {"route": {"type":"string","default":"/inventory"}}
                }
            }),
            json!({
                "name": "ask",
                "description": "Ask the decision model a choice question.",
                "inputSchema": {
                    "type":"object",
                    "properties": {
                        "prompt": {"type":"string"},
                        "options": {"type":"array","items":{"type":"string"}}
                    },
                    "required": ["prompt","options"]
                }
            }),
            json!({
                "name": "schema",
                "description": "Machine-readable contract (entities, commands, tools, REST).",
                "inputSchema": {"type":"object","properties":{}}
            }),
        ]
    }

    /// Stable machine-readable contract for agents (`orbe schema --json`).
    fn schema_json() -> Value {
        json!({
            "name": "orbe",
            "version": env!("CARGO_PKG_VERSION"),
            "mcp_protocol": PROTOCOL_VERSION,
            "contract": "UI, REST, CLI and MCP share one module contract (crate::flow)",
            "env": ["ORBE_URL", "ORBE_PASSWORD"],
            "entities": {
                "product": {"id":"sku","fields":["sku","name","price_cents","stock","min_stock","category","supplier"]},
                "movement": {"fields":["product","kind","qty","reason","at"]},
                "stock_adjustment": {"input":["idempotency_key","actor","product_id","kind","qty","reason","dry_run"]},
                "task": {"states":["working","checking","ready","needs_decision"]},
                "dirty_proposal": {"kinds":["duplicate-sku","near-duplicate","typo","mixed-units","absurd-price"]},
                "decision": {"questions":["noul","choice","score","text","date","span","box"]}
            },
            "commands": [
                {"name":"products","args":["[q]"],"rest":"GET /api/v1/inventory/products"},
                {"name":"alerts","args":[],"rest":"GET /api/v1/inventory/alerts"},
                {"name":"adjust","args":["<product> <in|out|adjust> <qty>","--reason","--dry-run","--actor"],"rest":"POST /api/v1/assistant/stock-adjustments"},
                {"name":"undo","args":["<receipt-id>","--reason","--actor"],"rest":"POST /api/v1/assistant/receipts/{id}/undo"},
                {"name":"tasks","args":[],"rest":"GET /api/v1/assistant/tasks"},
                {"name":"task","args":["<title>","--kind","--estimated","--approval"],"rest":"POST /api/v1/assistant/tasks"},
                {"name":"dirty","args":[],"rest":"GET /api/v1/assistant/dirty-data"},
                {"name":"context","args":["--route"],"rest":"POST /api/v1/assistant/context"},
                {"name":"ask","args":["<prompt> <option>..."],"rest":"POST /api/v1/assistant/decisions"},
                {"name":"schema","args":[],"rest":null},
                {"name":"mcp","args":[],"rest":null},
                {"name":"tui","args":[],"rest":null},
                {"name":"backup","args":[],"rest":"GET /api/v1/admin/backup"},
                {"name":"restore","args":["<file>"],"rest":"POST /api/v1/admin/restore"}
            ],
            "tools": tools_schema()
        })
    }

    fn arg_str(args: &Value, key: &str) -> Option<String> {
        args.get(key)
            .and_then(|v| v.as_str())
            .map(|s| s.to_string())
    }

    fn require_str(args: &Value, key: &str) -> Result<String, (i64, String)> {
        arg_str(args, key).ok_or_else(|| (-32602, format!("missing required argument `{key}`")))
    }

    async fn mcp_tools_call(params: &Value) -> Result<Value, (i64, String)> {
        let name = params.get("name").and_then(|v| v.as_str()).unwrap_or("");
        let args = params
            .get("arguments")
            .cloned()
            .unwrap_or_else(|| json!({}));
        let cmd = match name {
            "list_products" => Cmd::Products {
                q: arg_str(&args, "q"),
            },
            "alerts" => Cmd::Alerts,
            "dirty_data" => Cmd::Dirty,
            "list_tasks" => Cmd::Tasks,
            "adjust_stock" => {
                let product = require_str(&args, "product_id")?;
                let kind = require_str(&args, "kind")?;
                let qty = args
                    .get("qty")
                    .and_then(|v| v.as_i64())
                    .ok_or_else(|| (-32602, "missing required argument `qty`".to_string()))?
                    as i32;
                Cmd::Adjust {
                    product,
                    kind,
                    qty,
                    reason: arg_str(&args, "reason").unwrap_or_else(|| "mcp".to_string()),
                    dry_run: args
                        .get("dry_run")
                        .and_then(|v| v.as_bool())
                        .unwrap_or(false),
                    actor: arg_str(&args, "actor").unwrap_or_else(|| "mcp".to_string()),
                }
            }
            "undo_receipt" => Cmd::Undo {
                receipt: require_str(&args, "receipt")?,
                reason: arg_str(&args, "reason").unwrap_or_else(|| "mcp undo".to_string()),
                actor: arg_str(&args, "actor").unwrap_or_else(|| "mcp".to_string()),
            },
            "submit_task" => {
                let kind = arg_str(&args, "kind").unwrap_or_else(|| "simple".to_string());
                if kind != "simple" && kind != "planned" {
                    return Err((-32602, "kind must be `simple` or `planned`".into()));
                }
                Cmd::TaskSubmit {
                    title: require_str(&args, "title")?,
                    kind,
                    estimated: args
                        .get("estimated_secs")
                        .and_then(|v| v.as_u64())
                        .unwrap_or(1) as u32,
                    approval: args
                        .get("requires_approval")
                        .and_then(|v| v.as_bool())
                        .unwrap_or(false),
                }
            }
            "capture_context" => Cmd::Context {
                route: arg_str(&args, "route").unwrap_or_else(|| "/inventory".to_string()),
            },
            "ask" => {
                let prompt = require_str(&args, "prompt")?;
                let options: Vec<String> = args
                    .get("options")
                    .and_then(|v| v.as_array())
                    .map(|a| {
                        a.iter()
                            .filter_map(|x| x.as_str().map(|s| s.to_string()))
                            .collect()
                    })
                    .unwrap_or_default();
                if options.is_empty() {
                    return Err((
                        -32602,
                        "options must be a non-empty array of strings".into(),
                    ));
                }
                Cmd::Decide { prompt, options }
            }
            "schema" => {
                return Ok(json!({
                    "content": [{"type":"text","text": schema_json().to_string()}],
                    "isError": false
                }));
            }
            other => return Err((-32602, format!("unknown tool `{other}`"))),
        };
        match exec(&cmd, true).await {
            Ok(out) => Ok(json!({
                "content": [{"type":"text","text": out}],
                "isError": false
            })),
            Err(e) => Ok(json!({
                "content": [{"type":"text","text": e}],
                "isError": true
            })),
        }
    }

    /// One MCP JSON-RPC message → optional response (`None` for notifications).
    async fn mcp_handle(req: &Value) -> Option<Value> {
        let id = req.get("id").cloned();
        let method = req.get("method").and_then(|v| v.as_str()).unwrap_or("");
        let params = req.get("params").cloned().unwrap_or_else(|| json!({}));
        let outcome: Result<Value, (i64, String)> = match method {
            "initialize" => Ok(json!({
                "protocolVersion": PROTOCOL_VERSION,
                "capabilities": {"tools": {}},
                "serverInfo": {"name": "orbe", "version": env!("CARGO_PKG_VERSION")}
            })),
            "ping" => Ok(json!({})),
            "notifications/initialized" | "notifications/cancelled" => Ok(Value::Null),
            "tools/list" => Ok(json!({"tools": tools_schema()})),
            "tools/call" => mcp_tools_call(&params).await,
            other => Err((-32601, format!("method not found: {other}"))),
        };
        let Some(id) = id else {
            return None; // JSON-RPC notification: no response
        };
        Some(match outcome {
            Ok(result) => json!({"jsonrpc": "2.0", "id": id, "result": result}),
            Err((code, message)) => {
                json!({"jsonrpc": "2.0", "id": id, "error": {"code": code, "message": message}})
            }
        })
    }

    /// MCP server over stdio: newline-delimited JSON-RPC 2.0.
    async fn mcp_loop() {
        use std::io::{BufRead, Write};
        let stdin = std::io::stdin();
        let mut stdout = std::io::stdout();
        for line in stdin.lock().lines() {
            let Ok(line) = line else { break };
            let trimmed = line.trim();
            if trimmed.is_empty() {
                continue;
            }
            let req: Value = match serde_json::from_str(trimmed) {
                Ok(v) => v,
                Err(e) => {
                    let resp = json!({"jsonrpc":"2.0","id":null,"error":{"code":-32700,"message":format!("parse error: {e}")}});
                    let _ = writeln!(stdout, "{resp}");
                    let _ = stdout.flush();
                    continue;
                }
            };
            if let Some(resp) = mcp_handle(&req).await {
                let _ = writeln!(stdout, "{resp}");
                let _ = stdout.flush();
            }
        }
    }

    fn human(cmd: &Cmd, v: &Value) -> String {
        match cmd {
            Cmd::Products { .. } | Cmd::Alerts => v
                .as_array()
                .map(|a| {
                    a.iter()
                        .map(|p| {
                            format!(
                                "{} {} stock={} price={}",
                                p["sku"].as_str().unwrap_or("?"),
                                p["name"].as_str().unwrap_or("?"),
                                p["stock"],
                                p["price_cents"]
                            )
                        })
                        .collect::<Vec<_>>()
                        .join("\n")
                })
                .unwrap_or_default(),
            Cmd::Dirty => v
                .as_array()
                .map(|a| {
                    a.iter()
                        .map(|p| {
                            format!(
                                "{} [{}] {}",
                                p["kind"].as_str().unwrap_or("?"),
                                p["subject_ids"],
                                p["summary"].as_str().unwrap_or("")
                            )
                        })
                        .collect::<Vec<_>>()
                        .join("\n")
                })
                .unwrap_or_default(),
            Cmd::Tasks => v
                .as_array()
                .map(|a| {
                    a.iter()
                        .map(|t| {
                            format!(
                                "{} [{}] {}",
                                t["id"].as_str().unwrap_or("?"),
                                t["state"].as_str().unwrap_or("?"),
                                t["title"].as_str().unwrap_or("")
                            )
                        })
                        .collect::<Vec<_>>()
                        .join("\n")
                })
                .unwrap_or_default(),
            Cmd::Adjust { .. } | Cmd::Undo { .. } => {
                let changes: Vec<String> = v["changes"]
                    .as_array()
                    .map(|a| {
                        a.iter()
                            .map(|c| {
                                format!(
                                    "{}:{}→{}",
                                    c["field"].as_str().unwrap_or("?"),
                                    c["before"].as_str().unwrap_or("?"),
                                    c["after"].as_str().unwrap_or("?")
                                )
                            })
                            .collect()
                    })
                    .unwrap_or_default();
                format!(
                    "receipt={} dry_run={} rolled_back={} {}",
                    v["id"].as_str().unwrap_or("?"),
                    v["dry_run"],
                    v["rolled_back"],
                    changes.join(" ")
                )
            }
            Cmd::TaskSubmit { .. } => format!(
                "task={} state={} br={}",
                v["id"].as_str().unwrap_or("?"),
                v["state"].as_str().unwrap_or("?"),
                v["br_id"]
            ),
            Cmd::Context { .. } => format!(
                "{} · {} · {}",
                v["route"].as_str().unwrap_or("?"),
                v["privacy_line"].as_str().unwrap_or(""),
                v["id"].as_str().unwrap_or("")
            ),
            Cmd::Decide { .. } => {
                let r = &v["routed"][0];
                format!(
                    "model={} band={} p={} answer={}",
                    v["response"]["model"].as_str().unwrap_or("?"),
                    r["band"].as_str().unwrap_or("?"),
                    r["probability"],
                    r["answer"]
                )
            }
            Cmd::Backup => format!(
                "backup format={} version={} backend={} created_at={} b64_bytes={}",
                v["format"].as_str().unwrap_or("?"),
                v["version"],
                v["backend"].as_str().unwrap_or("?"),
                v["created_at"].as_str().unwrap_or("?"),
                v["data"].as_str().map(|s| s.len()).unwrap_or(0)
            ),
            Cmd::Restore { .. } => format!(
                "restored format={} version={} bytes={}",
                v["format"].as_str().unwrap_or("?"),
                v["version"],
                v["bytes"]
            ),
            Cmd::Schema | Cmd::Mcp | Cmd::Tui | Cmd::Help => String::new(),
        }
    }

    pub(crate) async fn exec(cmd: &Cmd, json_out: bool) -> Result<String, String> {
        let value = match cmd {
            Cmd::Help => return Ok(HELP.to_string()),
            Cmd::Schema => {
                return Ok(serde_json::to_string_pretty(&schema_json()).unwrap_or_default());
            }
            Cmd::Mcp => unreachable!("mcp loops in run()"),
            Cmd::Products { q } => {
                let path = match q {
                    Some(t) if !t.trim().is_empty() => {
                        format!("/api/v1/inventory/products?q={}", urlencode(t))
                    }
                    _ => "/api/v1/inventory/products".to_string(),
                };
                request("GET", &path, None).await?
            }
            Cmd::Alerts => request("GET", "/api/v1/inventory/alerts", None).await?,
            Cmd::Adjust {
                product,
                kind,
                qty,
                reason,
                dry_run,
                actor,
            } => {
                request(
                    "POST",
                    "/api/v1/assistant/stock-adjustments",
                    Some(json!({
                        "idempotency_key": key(),
                        "actor": actor,
                        "product_id": product,
                        "kind": kind,
                        "qty": qty,
                        "reason": reason,
                        "dry_run": dry_run,
                    })),
                )
                .await?
            }
            Cmd::Undo {
                receipt,
                reason,
                actor,
            } => {
                request(
                    "POST",
                    &format!("/api/v1/assistant/receipts/{receipt}/undo"),
                    Some(json!({ "actor": actor, "reason": reason })),
                )
                .await?
            }
            Cmd::Tasks => request("GET", "/api/v1/assistant/tasks", None).await?,
            Cmd::TaskSubmit {
                title,
                kind,
                estimated,
                approval,
            } => {
                request(
                    "POST",
                    "/api/v1/assistant/tasks",
                    Some(json!({
                        "title": title,
                        "kind": kind,
                        "estimated_secs": estimated,
                        "requires_approval": approval,
                    })),
                )
                .await?
            }
            Cmd::Dirty => request("GET", "/api/v1/assistant/dirty-data", None).await?,
            Cmd::Context { route } => {
                request(
                    "POST",
                    "/api/v1/assistant/context",
                    Some(json!({ "route": route })),
                )
                .await?
            }
            Cmd::Decide { prompt, options } => {
                request(
                    "POST",
                    "/api/v1/assistant/decisions",
                    Some(json!({
                        "questions": [{
                            "type": "choice",
                            "id": "intent",
                            "prompt": prompt,
                            "options": options,
                        }]
                    })),
                )
                .await?
            }
            Cmd::Backup => request("GET", "/api/v1/admin/backup", None).await?,
            Cmd::Restore { file } => {
                let raw = std::fs::read_to_string(file)
                    .map_err(|e| format!("cannot read backup `{file}`: {e}"))?;
                let body: Value =
                    serde_json::from_str(&raw).map_err(|e| format!("bad backup json: {e}"))?;
                request("POST", "/api/v1/admin/restore", Some(body)).await?
            }
            Cmd::Tui => unreachable!("tui loops in run()"),
        };
        if json_out {
            Ok(serde_json::to_string_pretty(&value).unwrap_or_default())
        } else {
            Ok(human(cmd, &value))
        }
    }

    fn urlencode(s: &str) -> String {
        s.chars()
            .map(|c| {
                if c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.' | '~') {
                    c.to_string()
                } else {
                    format!("%{:02X}", c as u32)
                }
            })
            .collect()
    }

    pub(crate) fn line_to_args(line: &str) -> Vec<String> {
        line.split_whitespace().map(String::from).collect()
    }

    pub async fn run() {
        let args: Vec<String> = std::env::args().skip(1).collect();
        match parse(&args) {
            Err(e) => {
                eprintln!("orbe: {e}");
                std::process::exit(2);
            }
            Ok((Cmd::Tui, _)) => {
                if let Err(e) = crate::tui::run().await {
                    eprintln!("orbe tui: {e}");
                    std::process::exit(1);
                }
            }
            Ok((Cmd::Mcp, _)) => mcp_loop().await,
            Ok((cmd, json_out)) => match exec(&cmd, json_out).await {
                Ok(out) => println!("{out}"),
                Err(e) => {
                    eprintln!("orbe: {e}");
                    std::process::exit(1);
                }
            },
        }
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        fn a(items: &[&str]) -> Vec<String> {
            items.iter().map(|s| s.to_string()).collect()
        }

        #[test]
        fn parses_commands_and_json_flag() {
            let (c, j) = parse(&a(&["products", "coca", "--json"])).unwrap();
            assert!(j);
            assert!(matches!(c, Cmd::Products { q: Some(ref q) } if q == "coca"));

            let (c, j) = parse(&a(&[
                "adjust",
                "A1",
                "in",
                "5",
                "--reason",
                "receive",
                "--dry-run",
            ]))
            .unwrap();
            assert!(!j);
            match c {
                Cmd::Adjust {
                    product,
                    kind,
                    qty,
                    reason,
                    dry_run,
                    ..
                } => {
                    assert_eq!(product, "A1");
                    assert_eq!(kind, "in");
                    assert_eq!(qty, 5);
                    assert_eq!(reason, "receive");
                    assert!(dry_run);
                }
                _ => panic!("wrong variant"),
            }

            let (c, _) =
                parse(&a(&["task", "Reponer", "--kind", "planned", "--approval"])).unwrap();
            match c {
                Cmd::TaskSubmit {
                    title,
                    kind,
                    approval,
                    ..
                } => {
                    assert_eq!(title, "Reponer");
                    assert_eq!(kind, "planned");
                    assert!(approval);
                }
                _ => panic!("wrong variant"),
            }

            assert!(matches!(parse(&a(&["tui"])).unwrap().0, Cmd::Tui));
            assert!(matches!(parse(&a(&["schema"])).unwrap().0, Cmd::Schema));
            assert!(matches!(parse(&a(&["mcp"])).unwrap().0, Cmd::Mcp));
            assert!(matches!(parse(&a(&["backup"])).unwrap().0, Cmd::Backup));
            match parse(&a(&["restore", "snap.json"])).unwrap().0 {
                Cmd::Restore { file } => assert_eq!(file, "snap.json"),
                _ => panic!("wrong variant"),
            }
            assert!(parse(&a(&["restore"])).is_err());
            assert!(matches!(parse(&[]).unwrap().0, Cmd::Help));
            assert!(parse(&a(&["nope"])).is_err());
            assert!(parse(&a(&["undo"])).is_err());
        }

        #[test]
        fn schema_and_tools_are_stable_and_complete() {
            let s = schema_json();
            assert_eq!(s["name"], "orbe");
            assert!(s["entities"]["product"]["fields"]
                .as_array()
                .unwrap()
                .iter()
                .any(|f| f == "price_cents"));
            let cmds: Vec<&str> = s["commands"]
                .as_array()
                .unwrap()
                .iter()
                .filter_map(|c| c["name"].as_str())
                .collect();
            for want in [
                "products", "alerts", "adjust", "undo", "tasks", "task", "dirty", "context", "ask",
                "schema", "mcp", "backup", "restore",
            ] {
                assert!(cmds.contains(&want), "schema missing command {want}");
            }
            let tool_defs = tools_schema();
            let tools: Vec<&str> = tool_defs
                .iter()
                .filter_map(|t| t["name"].as_str())
                .collect();
            for want in [
                "list_products",
                "alerts",
                "dirty_data",
                "list_tasks",
                "adjust_stock",
                "undo_receipt",
                "submit_task",
                "capture_context",
                "ask",
                "schema",
            ] {
                assert!(tools.contains(&want), "missing tool {want}");
            }
            for t in tools_schema() {
                assert!(
                    t["description"].as_str().is_some(),
                    "tool {} needs description",
                    t["name"]
                );
                assert_eq!(t["inputSchema"]["type"], "object");
            }
        }

        #[tokio::test]
        async fn mcp_initialize_list_and_errors() {
            let init =
                mcp_handle(&json!({"jsonrpc":"2.0","id":1,"method":"initialize","params":{}}))
                    .await
                    .unwrap();
            assert_eq!(init["result"]["protocolVersion"], PROTOCOL_VERSION);
            assert_eq!(init["result"]["serverInfo"]["name"], "orbe");

            let list =
                mcp_handle(&json!({"jsonrpc":"2.0","id":2,"method":"tools/list","params":{}}))
                    .await
                    .unwrap();
            assert!(list["result"]["tools"].as_array().unwrap().len() >= 10);

            // notification → no response
            assert!(
                mcp_handle(&json!({"jsonrpc":"2.0","method":"notifications/initialized"}))
                    .await
                    .is_none()
            );

            let unknown = mcp_handle(&json!({"jsonrpc":"2.0","id":3,"method":"nope"}))
                .await
                .unwrap();
            assert_eq!(unknown["error"]["code"], -32601);

            // schema tool needs no network
            let call = mcp_handle(&json!({"jsonrpc":"2.0","id":4,"method":"tools/call","params":{"name":"schema","arguments":{}}}))
                .await
                .unwrap();
            assert_eq!(call["result"]["isError"], false);
            let text = call["result"]["content"][0]["text"].as_str().unwrap();
            let parsed: Value = serde_json::from_str(text).unwrap();
            assert_eq!(parsed["name"], "orbe");

            // missing required argument → protocol error, no HTTP
            let bad = mcp_handle(&json!({"jsonrpc":"2.0","id":5,"method":"tools/call","params":{"name":"adjust_stock","arguments":{"product_id":"A1"}}}))
                .await
                .unwrap();
            assert_eq!(bad["error"]["code"], -32602);
        }

        #[test]
        fn encodes_query_values() {
            assert_eq!(urlencode("coca cola"), "coca%20cola");
            assert_eq!(urlencode("a-b_c.d"), "a-b_c.d");
        }
    }
}

#[cfg(feature = "server")]
#[tokio::main]
async fn main() {
    cli::run().await;
}

#[cfg(not(feature = "server"))]
fn main() {
    eprintln!("orbe CLI requires the `server` feature");
    std::process::exit(2);
}

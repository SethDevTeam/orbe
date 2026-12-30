//! `orbe` CLI — the same module contract as UI and REST (T46, C18).
//!
//! Every verb maps 1:1 to a REST endpoint under `/api/v1/{inventory,assistant}`;
//! `--json` prints the raw response for agents, otherwise a dense human line.
//! `ORBE_URL` selects the server (default `http://localhost:8080`).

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
        Tui,
        Help,
    }

    pub fn parse(args: &[String]) -> Result<(Cmd, bool), String> {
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
            [c] if c == "tui" => Cmd::Tui,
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
  orbe tui                            minimal line REPL (Ctrl-D to quit)
Environment: ORBE_URL (default http://localhost:8080)";

    async fn request(method: &str, path: &str, body: Option<Value>) -> Result<Value, String> {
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
            Cmd::Tui | Cmd::Help => String::new(),
        }
    }

    pub async fn exec(cmd: &Cmd, json_out: bool) -> Result<String, String> {
        let value = match cmd {
            Cmd::Help => return Ok(HELP.to_string()),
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

    fn line_to_args(line: &str) -> Vec<String> {
        line.split_whitespace().map(String::from).collect()
    }

    pub async fn run() {
        let args: Vec<String> = std::env::args().skip(1).collect();
        match parse(&args) {
            Err(e) => {
                eprintln!("orbe: {e}");
                std::process::exit(2);
            }
            Ok((Cmd::Tui, _)) => tui_loop().await,
            Ok((cmd, json_out)) => match exec(&cmd, json_out).await {
                Ok(out) => println!("{out}"),
                Err(e) => {
                    eprintln!("orbe: {e}");
                    std::process::exit(1);
                }
            },
        }
    }

    /// Minimal line REPL: each line is an `orbe` command (without the binary).
    async fn tui_loop() {
        println!("orbe tui · escribe `help` o `products`; Ctrl-D para salir");
        let mut buf = String::new();
        loop {
            use std::io::{BufRead, Write};
            print!("orbe> ");
            let _ = std::io::stdout().flush();
            buf.clear();
            if std::io::stdin().lock().read_line(&mut buf).unwrap_or(0) == 0 {
                println!();
                break;
            }
            let line = buf.trim();
            if line.is_empty() {
                continue;
            }
            if line == "quit" || line == "exit" {
                break;
            }
            match parse(&line_to_args(line)) {
                Ok((Cmd::Tui, _)) => println!("(ya estás en tui)"),
                Ok((cmd, json_out)) => match exec(&cmd, json_out).await {
                    Ok(out) => println!("{out}"),
                    Err(e) => println!("error: {e}"),
                },
                Err(e) => println!("error: {e}"),
            }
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
            assert!(matches!(parse(&[]).unwrap().0, Cmd::Help));
            assert!(parse(&a(&["nope"])).is_err());
            assert!(parse(&a(&["undo"])).is_err());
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

mod cli;
mod editor;
mod lsp;
mod packages;
mod site;
use serde_json::{Value, json};
use std::io::{self, Read};
use tiny_http::{Header, Method, Response, Server};
use zkorchid::run;
const HOST: &str = "127.0.0.1:7341";
fn main() -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    let action = std::env::args().nth(1);
    if action.as_deref() == Some("--tailscale") {
        let ip = std::process::Command::new("tailscale")
            .args(["ip", "-4"])
            .output()?;
        let addr: std::net::Ipv4Addr = std::str::from_utf8(&ip.stdout)?.trim().parse()?;
        if !ip.status.success() || !matches!(addr.octets(), [100, 64..=127, _, _]) {
            return Err("No active Tailscale IPv4 address.".into());
        }
        let remote = format!("{addr}:7341");
        let tail = Server::http(&remote)?;
        let local = Server::http(HOST)?;
        std::thread::spawn(move || serve(tail, &remote));
        serve(local, HOST);
    } else if let Some(action) = action {
        return cli::command(&action, &std::env::args().skip(2).collect::<Vec<_>>());
    } else {
        serve(Server::http(HOST)?, HOST)
    }
    Ok(())
}
fn serve(server: Server, host: &str) {
    let origin = format!("http://{host}");
    println!("zkOrchid on {origin}");
    for mut req in server.incoming_requests() {
        let header = |name: &'static str| {
            req.headers()
                .iter()
                .find(|h| h.field.equiv(name))
                .map(|h| h.value.as_str())
        };
        let path = req.url().to_string();
        if header("Host") != Some(host) {
            let _ = req.respond(Response::empty(403));
            continue;
        }
        let (mime, body) = if req.method() == &Method::Post
            && header("Content-Type") == Some("application/json")
            && header("Origin") == Some(origin.as_str())
        {
            if req.body_length().is_none_or(|n| n > 32768) {
                let _ = req.respond(Response::empty(413));
                continue;
            }
            let result = serde_json::from_reader::<_, Value>(req.as_reader().take(32769))
                .map_err(|_| "Invalid JSON.".to_owned())
                .and_then(|v| run(path.trim_start_matches('/'), &v));
            (
                "application/json",
                result
                    .unwrap_or_else(|e| json!({"error":e}))
                    .to_string()
                    .into_bytes(),
            )
        } else if matches!(req.method(), Method::Get | Method::Head) {
            let Some(page) = site::get(&path, &origin) else {
                let _ = req.respond(Response::empty(404));
                continue;
            };
            page
        } else {
            let _ = req.respond(Response::empty(403));
            continue;
        };
        let mut res = Response::from_data(body);
        for (key, val) in [
            ("Content-Type", mime),
            ("Cache-Control", "no-store"),
            (
                "Content-Security-Policy",
                "default-src 'self'; script-src 'self' 'wasm-unsafe-eval'; worker-src 'self'; frame-ancestors 'none'; base-uri 'none'; form-action 'none'",
            ),
        ] {
            res.add_header(Header::from_bytes(key, val).unwrap());
        }
        let _ = req.respond(res);
    }
}

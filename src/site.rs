use std::{fs, path::PathBuf};

const RELEASES: [(&str, &str, &str); 6] = [
    ("zkorchid-windows-x64.zip", "Windows", "x64 · ZIP"),
    ("zkorchid-linux-x64.tar.gz", "Linux", "x64 · TAR.GZ"),
    (
        "zkorchid-macos-arm64.tar.gz",
        "macOS",
        "Apple Silicon · TAR.GZ",
    ),
    (
        "zkorchid-0.3.1.vsix",
        "VS Code extension",
        "Language client · VSIX",
    ),
    (
        "zkorchid-sdk.zip",
        "Developer SDKs",
        "JS / TS / Python / Rust · ZIP",
    ),
    (
        "zkorchid-source.zip",
        "Complete source code",
        "Compiler, site & tools · ZIP",
    ),
];
const MANIFEST: &str = "SHA256SUMS";

fn downloads() -> Option<PathBuf> {
    Some(std::env::current_exe().ok()?.parent()?.join("downloads"))
}

fn release_page(template: &str) -> String {
    let mut cards = String::new();
    let mut verification = "Checksums are unavailable on this host.".to_owned();
    if let Some(dir) = downloads() {
        for (file, label, kind) in RELEASES {
            if let Ok(meta) = dir.join(file).metadata()
                && meta.is_file()
            {
                cards.push_str(&format!(
                    r#"<a download href="/downloads/{file}" aria-description="Download {file} from the GitHub release."><small>{kind}</small><strong>{label}</strong><span>{:.0} KiB <b aria-hidden="true">↓</b></span></a>"#,
                    meta.len() as f32 / 1024.0
                ));
            }
        }
        if dir.join(MANIFEST).is_file() {
            verification =
                r#"<a download href="/downloads/SHA256SUMS">Download SHA256SUMS ↓</a>"#.to_owned();
        }
    }
    if cards.is_empty() {
        cards.push_str("<p>This host has no release archives. Build from source using the instructions below.</p>");
    }
    template
        .replace("{{downloads}}", &cards)
        .replace("{{checksums}}", &verification)
}

pub fn get(path: &str, origin: &str) -> Option<(&'static str, Vec<u8>)> {
    let path = path.split('?').next()?;
    if matches!(path, "/llms" | "/llms.txt" | "/llms/") {
        let guide = include_str!("../LLMS.md").replace("](/", &format!("]({origin}/"));
        return Some(("text/plain; charset=utf-8", guide.into_bytes()));
    }
    if let Some(name) = path.strip_prefix("/downloads/")
        && !name.is_empty()
    {
        if name != MANIFEST && !RELEASES.iter().any(|(n, _, _)| name == *n) {
            return None;
        }
        return Some((
            "application/octet-stream",
            fs::read(downloads()?.join(name)).ok()?,
        ));
    }
    if let Some(name) = path.strip_prefix("/packages/") {
        let (_, src) = zkorchid::MODULES.iter().find(|(n, _)| name == *n)?;
        return Some(("text/plain; charset=utf-8", src.as_bytes().to_vec()));
    }
    let canonical = match path {
        "/guide" => "/docs",
        "/install" | "/downloads/" => "/downloads",
        _ => path,
    };
    let (title, description, content) = match canonical {
        "/" => (
            "zkOrchid · Private computation for Zcash developers",
            "Write private rules, verify Halo 2 proofs locally and prepare shielded Zcash payment requests.",
            release_page(include_str!("../web/home.html")),
        ),
        "/docs" => (
            "Language reference · zkOrchid",
            "Write your first zkOrchid program, define private inputs and verify a proof. Explore the syntax, CLI commands and wallet APIs.",
            include_str!("../web/guide.html").to_owned(),
        ),
        "/playground" => (
            "Proof playground · zkOrchid",
            "Run zkOrchid code, generate a Halo 2 proof and verify it in your browser. Create a shielded Zcash payment request.",
            include_str!("../web/playground.html").to_owned(),
        ),
        "/tools" => (
            "Developer tools · zkOrchid",
            "Inspect a circuit, trace how private inputs affect public results and connect a Zcash testnet wallet using the Rust SDK.",
            include_str!("../web/tools.html").to_owned(),
        ),
        "/packages" => (
            "Package catalog · zkOrchid",
            "Browse zkOrchid modules for payment rules and ranges. Read the source, import a module or package your own functions.",
            include_str!("../web/packages.html").to_owned(),
        ),
        "/downloads" => (
            "Downloads · zkOrchid",
            "Get the zkOrchid compiler for Windows, Linux or macOS, plus the VS Code extension, developer SDKs and complete source code.",
            release_page(include_str!("../web/install.html")),
        ),
        "/mainnet" => (
            "A shielded payment on Zcash mainnet · zkOrchid",
            "Follow a 0.005 ZEC self-payment from a zkOrchid invoice to Zcash block 3,738,104. Check the transaction, invoice source and signed report.",
            include_str!("../web/mainnet.html").replace(
                "{{invoice}}",
                include_str!("../examples/mainnet.zko").trim_end(),
            ),
        ),
        "/verification" => (
            "Verify downloads and proofs · zkOrchid",
            "Check a download against the published SHA-256 checksums on your device or verify a proof against the original program.",
            release_page(include_str!("../web/verification.html")),
        ),
        "/registry" => {
            return Some((
                "application/json",
                crate::packages::registry().to_string().into_bytes(),
            ));
        }
        _ => {
            let (mime, bytes): (&str, &[u8]) = match path {
                "/sdk" => (
                    "text/plain; charset=utf-8",
                    include_bytes!("../sdk/README.md"),
                ),
                "/invoice.zko" => ("text/plain", include_bytes!("../examples/invoice.zko")),
                "/mainnet.zko" => ("text/plain", include_bytes!("../examples/mainnet.zko")),
                "/mainnet.json" => ("application/json", include_bytes!("../web/mainnet.json")),
                "/mainnet.json.sig" => ("text/plain", include_bytes!("../web/mainnet.json.sig")),
                "/qrcode.js" => ("text/javascript", include_bytes!("../web/qrcode.js")),
                "/hints.js" => ("text/javascript", include_bytes!("../web/hints.js")),
                "/lab.js" => ("text/javascript", include_bytes!("../web/lab.js")),
                "/threshold.json" => (
                    "application/json",
                    include_bytes!("../examples/threshold.json"),
                ),
                "/basket.json" => (
                    "application/json",
                    include_bytes!("../examples/basket.json"),
                ),
                "/verify.js" => ("text/javascript", include_bytes!("../web/verify.js")),
                "/threshold.zko" => ("text/plain", include_bytes!("../examples/threshold.zko")),
                "/clamp.zko" => ("text/plain", include_bytes!("../examples/clamp.zko")),
                "/basket.zko" => ("text/plain", include_bytes!("../examples/basket.zko")),
                "/split.zko" => ("text/plain", include_bytes!("../examples/split.zko")),
                "/split.json" => ("application/json", include_bytes!("../examples/split.json")),
                "/diagrams/01-disclosure.svg" => (
                    "image/svg+xml",
                    include_bytes!("../docs/diagrams/01-disclosure.svg"),
                ),
                "/diagrams/02-proof-flow.svg" => (
                    "image/svg+xml",
                    include_bytes!("../docs/diagrams/02-proof-flow.svg"),
                ),
                "/diagrams/03-tamper-check.svg" => (
                    "image/svg+xml",
                    include_bytes!("../docs/diagrams/03-tamper-check.svg"),
                ),
                "/diagrams/04-basket.svg" => (
                    "image/svg+xml",
                    include_bytes!("../docs/diagrams/04-basket.svg"),
                ),
                "/diagrams/05-invoice.svg" => (
                    "image/svg+xml",
                    include_bytes!("../docs/diagrams/05-invoice.svg"),
                ),
                "/diagrams/06-coverage.svg" => (
                    "image/svg+xml",
                    include_bytes!("../docs/diagrams/06-coverage.svg"),
                ),
                "/zkorchid-share.jpg" => {
                    ("image/jpeg", include_bytes!("../web/zkorchid-share.jpg"))
                }
                "/orchid.png" => ("image/png", include_bytes!("../web/orchid.png")),
                "/flowers/unfurl.webp" => {
                    ("image/webp", include_bytes!("../web/flowers/unfurl.webp"))
                }
                "/flowers/sprig.webp" => {
                    ("image/webp", include_bytes!("../web/flowers/sprig.webp"))
                }
                "/flowers/silk.webp" => ("image/webp", include_bytes!("../web/flowers/silk.webp")),
                "/flowers/blush.webp" => {
                    ("image/webp", include_bytes!("../web/flowers/blush.webp"))
                }
                "/flowers/nocturne.webp" => {
                    ("image/webp", include_bytes!("../web/flowers/nocturne.webp"))
                }
                "/flowers/porcelain.webp" => (
                    "image/webp",
                    include_bytes!("../web/flowers/porcelain.webp"),
                ),
                "/flowers/canopy.webp" => {
                    ("image/webp", include_bytes!("../web/flowers/canopy.webp"))
                }
                "/style.css" => ("text/css", include_bytes!("../web/style.css")),
                "/docs.js" => ("text/javascript", include_bytes!("../web/docs.js")),
                "/spec" => ("text/plain; charset=utf-8", include_bytes!("../SPEC.md")),
                "/security" => (
                    "text/plain; charset=utf-8",
                    include_bytes!("../SECURITY.md"),
                ),
                "/app.js" => ("text/javascript", include_bytes!("../web/app.js")),
                "/worker.js" => ("text/javascript", include_bytes!("../web/worker.js")),
                "/runtime/zkorchid.js" => (
                    "text/javascript",
                    include_bytes!("../web/runtime/zkorchid.js"),
                ),
                "/runtime/zkorchid_bg.wasm" => (
                    "application/wasm",
                    include_bytes!("../web/runtime/zkorchid_bg.wasm"),
                ),
                _ => return None,
            };
            return Some((mime, bytes.to_vec()));
        }
    };
    let script = if canonical == "/playground" {
        r#"<script defer src="/lab.js"></script><script defer src="/app.js"></script>"#
    } else if content.contains("{{studio}}") {
        r#"<script defer src="/app.js"></script>"#
    } else if path == "/verification" {
        r#"<script type="module" src="/verify.js"></script>"#
    } else if matches!(canonical, "/docs" | "/mainnet") {
        r#"<script defer src="/docs.js"></script>"#
    } else {
        ""
    };
    let body = include_str!("../web/index.html")
        .replace("{{script}}", script)
        .replace("{{canonical}}", canonical)
        .replace("{{title}}", title)
        .replace("{{description}}", description)
        .replace("{{content}}", &content)
        .replace("{{studio}}", include_str!("../web/studio.html"))
        .replace(
            "{{profile}}",
            if canonical == "/playground" {
                include_str!("../web/profile.html")
            } else {
                ""
            },
        );
    Some(("text/html; charset=utf-8", body.into_bytes()))
}

#[cfg(test)]
mod tests {
    use super::get;
    #[test]
    fn homepage_uses_the_orchid_photographs() {
        let host = "http://127.0.0.1:7341";
        let home = String::from_utf8(get("/?look=3", host).unwrap().1).unwrap();
        assert!(home.contains("https://zkorchid.com/\""));
        assert!(
            !home
                .split("<main>")
                .nth(1)
                .unwrap()
                .split("</main>")
                .next()
                .unwrap()
                .contains("/orchid.png")
        );
        let css = include_str!("../web/style.css");
        for name in [
            "silk",
            "blush",
            "nocturne",
            "porcelain",
            "canopy",
            "unfurl",
            "sprig",
        ] {
            let path = format!("/flowers/{name}.webp");
            assert!(css.contains(&path));
            let (mime, bytes) = get(&path, host).unwrap();
            assert_eq!(mime, "image/webp");
            assert_eq!(&bytes[8..12], b"WEBP");
        }
    }

    #[test]
    fn pages_embed_their_diagrams() {
        let host = "http://127.0.0.1:7341";
        for (page, name) in [
            ("/", "01-disclosure"),
            ("/tools", "02-proof-flow"),
            ("/verification", "03-tamper-check"),
            ("/docs", "04-basket"),
            ("/tools", "05-invoice"),
            ("/docs", "06-coverage"),
        ] {
            let path = format!("/diagrams/{name}.svg");
            let html = String::from_utf8(get(page, host).unwrap().1).unwrap();
            assert!(html.contains(&format!(r#"<img src="{path}""#)));
            let (mime, image) = get(&path, host).unwrap();
            assert_eq!(mime, "image/svg+xml");
            assert!(image.starts_with(b"<svg "));
        }
    }

    #[test]
    fn playground_tools_are_available_on_the_full_page() {
        let host = "http://127.0.0.1:7341";
        for path in ["/", "/playground?view=invoice", "/downloads"] {
            let html = String::from_utf8(get(path, host).unwrap().1).unwrap();
            let full = path.starts_with("/playground");
            assert!(!html.contains("{{"));
            assert!(html.contains("github.com/ZKOrchid/zkOrchid/blob/main/README.md#install"));
            assert!(html.contains(r#"src="/hints.js""#));
            if path != "/downloads" {
                assert_eq!(html.matches("data-detail=").count(), 6);
                assert!(html.contains("Open file"));
                assert!(html.contains("Build .zkoc"));
            }
            assert_eq!(html.contains(r#"id="lab""#), full);
            assert_eq!(html.contains(r#"src="/lab.js""#), full);
            assert_eq!(html.contains(r#"id="invoice-qr""#), full);
        }
        for path in ["/lab.js", "/qrcode.js", "/hints.js"] {
            assert_eq!(get(path, host).unwrap().0, "text/javascript");
        }
        for path in ["/threshold.json", "/basket.json", "/split.json"] {
            let (mime, bytes) = get(path, host).unwrap();
            assert_eq!(mime, "application/json");
            let cases: Vec<serde_json::Value> = serde_json::from_slice(&bytes).unwrap();
            assert!(!cases.is_empty());
        }
    }

    #[test]
    fn guide_links_and_release_routes_resolve() {
        let host = "http://127.0.0.1:7341";
        let (mime, guide) = get("/llms", host).unwrap();
        assert!(mime.starts_with("text/plain"));
        assert_eq!(guide, get("/llms.txt", host).unwrap().1);
        let guide = String::from_utf8(guide).unwrap();
        assert!(guide.contains(&format!("]({host}/downloads)")));
        for link in guide.split("](").skip(1) {
            let path = link
                .strip_prefix(host)
                .unwrap()
                .split([')', '#'])
                .next()
                .unwrap();
            assert!(get(path, host).is_some(), "Missing {path}");
        }
        assert_eq!(get("/install", host), get("/downloads", host));
        assert!(get("/downloads/../Cargo.toml", host).is_none());
        assert!(get("/downloads/unknown.zip", host).is_none());
    }
}

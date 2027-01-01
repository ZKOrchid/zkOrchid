use super::*;
use base64::{Engine, engine::general_purpose::STANDARD};
use std::{fs, io::Write, path::Path};

const HELP: &str = "zkOrchid 0.4 · Zcash application language
  zkorchid [--tailscale]             Start the playground
  zkorchid new DIR                   Create a project
  zkorchid check PROGRAM             Check types and circuit size
  zkorchid check-all PROGRAM         Check every input up to 16 total bits
  zkorchid fmt PROGRAM               Write formatted source to stdout
  zkorchid wasm FILE OUTPUT.wasm      Export a standalone WebAssembly evaluator
  zkorchid packages                  Inspect the bundled registry
  zkorchid pack NAME VERSION FILE    Package a library as JSON on stdout
  zkorchid add FILE.json             Install a pinned local module
  zkorchid remove NAME               Remove an installed module
  zkorchid lsp                       Run the editor language server on stdio
  zkorchid build PROGRAM             Emit a portable .zkoc circuit to stdout
  zkorchid run PROGRAM               Evaluate inputs from stdin as JSON
  zkorchid prove PROGRAM             Read JSON inputs and emit a proof bundle
  zkorchid verify [BUNDLE] [PROGRAM] Inspect proof validity and the claimed result
  zkorchid verify-policy BUNDLE PROGRAM POLICY.json
                                     Require a trusted program, public inputs and result
  zkorchid test PROGRAM CASES        Run JSON test cases
  zkorchid invoice PROGRAM           Create a testnet ZIP 321 request for a JSON recipient
  zkorchid invoice-mainnet PROGRAM  Create a mainnet request only (no signing)

PROGRAM accepts .zko source or .zkoc compiled JSON. With no files, commands
read a JSON request containing source and inputs from stdin.";

fn read_json(input: impl Read) -> Result<Value, String> {
    let mut bytes = Vec::new();
    input
        .take(65537)
        .read_to_end(&mut bytes)
        .map_err(|e| e.to_string())?;
    if bytes.len() > 65536 {
        return Err("JSON exceeds 64 KiB.".into());
    }
    serde_json::from_slice(&bytes)
        .map_err(|e| format!("Invalid JSON at {}:{}.", e.line(), e.column()))
}

fn load(path: &str) -> Result<String, String> {
    let text = fs::read_to_string(path).map_err(|e| e.to_string())?;
    if !path.ends_with(".zkoc") {
        if !text.lines().any(|l| {
            l.trim_start().strip_prefix("import ").is_some_and(|m| {
                !zkorchid::MODULES
                    .iter()
                    .any(|(n, _)| m.trim().trim_end_matches(';') == *n)
            })
        }) {
            return Ok(text);
        }
        return zkorchid::expand(&text, |n| packages::read_module(Path::new(path), n));
    }
    let compiled = read_json(text.as_bytes())?;
    // Never trust instructions supplied by a third party. Reconstruct and check every operation.
    if run("build", &compiled)? != compiled {
        return Err("Circuit does not match its source.".into());
    }
    Ok(compiled["source"].as_str().unwrap().to_owned())
}

pub fn command(
    action: &str,
    args: &[String],
) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    if matches!(action, "pack" | "add" | "remove" | "packages") {
        return packages::command(action, args);
    }
    if action == "wasm"
        && let [src, out] = args
    {
        let data = run("wasm", &json!({"source":load(src)?}))?;
        let bytes = STANDARD.decode(data["wasm"].as_str().unwrap())?;
        fs::File::create_new(out)?.write_all(&bytes)?;
        return Ok(());
    }
    if action == "lsp" {
        return Ok(crate::lsp::serve()?);
    }
    if matches!(action, "--help" | "-h" | "help") {
        println!("{HELP}");
        return Ok(());
    }
    if action == "--version" {
        println!("zkorchid {}", env!("CARGO_PKG_VERSION"));
        return Ok(());
    }
    if action == "new" && args.len() == 1 {
        let dir = Path::new(&args[0]);
        fs::create_dir(dir)?;
        for (name, contents) in [
            ("main.zko", include_str!("../examples/threshold.zko")),
            ("tests.json", include_str!("../examples/threshold.json")),
        ] {
            fs::File::create_new(dir.join(name))?.write_all(contents.as_bytes())?;
        }
        println!("Project created. Run zkorchid test main.zko tests.json inside it.");
        return Ok(());
    }
    if action == "check"
        && let [file] = args
    {
        let src = load(file)?;
        if zkorchid::validate_module(&src).is_ok() {
            println!("{}", json!({"module":true}));
            return Ok(());
        }
    }
    let request = match (action, args) {
        ("test", [file, cases]) => {
            let source = load(file)?;
            let tests = read_json(fs::File::open(cases)?)?;
            let cases = tests
                .as_array()
                .filter(|xs| !xs.is_empty())
                .ok_or("Expected an array of test cases.")?;
            for (i, case) in cases.iter().enumerate() {
                let actual = run("test-case", &json!({"source":source,"case":case}))
                    .map_err(|e| format!("Case {}: {e}", i + 1))?;
                if actual["passed"] != true {
                    return Err(
                        format!("Case {} failed. Observed {}.", i + 1, actual["actual"]).into(),
                    );
                }
            }
            println!("{} tests passed", cases.len());
            return Ok(());
        }
        ("verify-policy", [file, program, policy]) => {
            json!({"bundle":read_json(fs::File::open(file)?)?, "source":load(program)?, "policy":read_json(fs::File::open(policy)?)?})
        }
        ("verify", [file] | [file, _]) => {
            let bundle = read_json(fs::File::open(file)?)?;
            if args.len() == 2 && bundle["source"] != load(&args[1])?.trim() {
                return Err("Proof source differs from expected program.".into());
            }
            bundle
        }
        ("check" | "check-all" | "fmt" | "build", [file]) => json!({"source":load(file)?}),
        ("run" | "prove" | "invoice" | "invoice-mainnet", [file]) => {
            let inputs = read_json(io::stdin())?;
            json!({"source":load(file)?,"inputs":inputs,"recipient":inputs["recipient"]})
        }
        (
            "verify" | "verify-policy" | "run" | "prove" | "build" | "check" | "check-all" | "fmt"
            | "invoice" | "invoice-mainnet",
            [],
        ) => read_json(io::stdin())?,
        _ => return Err(HELP.into()),
    };
    let output = run(action, &request)?;
    if action == "verify" {
        if args.len() < 2 {
            eprintln!("No trusted program supplied. The proof chose its own source.");
        }
        eprintln!("Proof only. Use verify-policy to require specific public inputs and a result.");
    }
    if action == "fmt" {
        print!("{}", output["source"].as_str().unwrap())
    } else {
        println!("{output}");
    }
    if output["valid"] == false || output["accepted"] == false {
        std::process::exit(1)
    }
    Ok(())
}

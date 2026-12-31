mod backend;
pub use lang::{MODULES, expand, validate_module};
mod lang;
use halo2_proofs::pasta::Fp;
mod proof;
use base64::{Engine, engine::general_purpose::STANDARD};
use lang::Program;
use proof::PROOF_VERSION;
use serde_json::{Value, json};
use zcash_keys::address::Address;
use zcash_protocol::{PoolType, consensus::TEST_NETWORK, value::Zatoshis};
use zip321::{Payment, TransactionRequest};

fn invoice_amount(source: &str) -> Result<Zatoshis, &'static str> {
    let parts = source.split_whitespace().collect::<Vec<_>>();
    let amount = match parts.as_slice() {
        [
            "invoice",
            "testnet",
            "{",
            "pay",
            "recipient",
            amount,
            "ZEC;",
            "}",
        ]
        | [
            "invoice",
            "testnet",
            "{",
            "recipient:",
            "ShieldedAddress;",
            "pay",
            "recipient",
            amount,
            "ZEC;",
            "}",
        ] => *amount,
        _ => {
            return Err(
                "Use invoice testnet { recipient: ShieldedAddress; pay recipient 0.25 ZEC; }",
            );
        }
    };
    let (whole, frac) = amount.split_once('.').unwrap_or((amount, "0"));
    let digits = |s: &str| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit());
    if !digits(whole) || !digits(frac) || frac.len() > 8 {
        return Err("Enter a positive amount with up to eight decimal places.");
    }
    let amount = format!("{whole}{frac:0<8}")
        .parse::<u64>()
        .ok()
        .filter(|a| *a > 0)
        .and_then(|n| Zatoshis::from_u64(n).ok())
        .ok_or("Amount outside the ZEC range.")?;
    Ok(amount)
}
pub fn testnet_payment(source: &str, recipient: &str) -> Result<(Address, Zatoshis), &'static str> {
    let amount = invoice_amount(source)?;
    let address = Address::decode(&TEST_NETWORK, recipient.trim())
        .ok_or("Enter a valid Zcash testnet address.")?;
    if !address.can_receive_as(PoolType::SAPLING) && !address.can_receive_as(PoolType::ORCHARD) {
        return Err("A shielded receiver is required.");
    }
    if address.can_receive_as(PoolType::TRANSPARENT) {
        return Err("Use a shielded-only address without a transparent receiver.");
    }
    Ok((address, amount))
}
fn invoice(source: &str, recipient: &str) -> Result<String, &'static str> {
    let (address, amount) = testnet_payment(source, recipient)?;
    let p = Payment::new(
        address.to_zcash_address(&TEST_NETWORK),
        Some(amount),
        None,
        None,
        None,
        vec![],
    )
    .map_err(|_| "Invalid payment.")?;
    Ok(TransactionRequest::new(vec![p])
        .map_err(|_| "Invalid request.")?
        .to_uri())
}

pub fn run(action: &str, v: &Value) -> Result<Value, String> {
    let source = v["source"].as_str().ok_or("Missing source.")?.trim();
    if source.len() > 8192
        || source.chars().any(|ch| {
            matches!(ch,'\u{202a}'..='\u{202e}'|'\u{2066}'..='\u{2069}')
                || ch.is_control() && !matches!(ch, '\n' | '\r' | '\t')
        })
    {
        return Err("Use at most 8192 bytes and no directional or hidden controls.".into());
    }
    if action == "invoice" {
        return Ok(json!({"uri":invoice(source,v["recipient"].as_str().unwrap_or(""))?}));
    }
    if matches!(action, "build" | "check" | "fmt")
        && source.split_whitespace().next() == Some("invoice")
    {
        let amount = invoice_amount(source)?;
        if action == "fmt" {
            let exact = source.split_whitespace().rev().nth(2).unwrap();
            return Ok(
                json!({"source":format!("invoice testnet {{\n    recipient: ShieldedAddress;\n    pay recipient {exact} ZEC;\n}}\n")}),
            );
        }
        return Ok(
            json!({"format":"zkorchid-invoice-2","source":source,"zatoshis":amount.into_u64()}),
        );
    }
    if action == "fmt" {
        return Ok(json!({"source":lang::format_source(source)?}));
    }
    let mut program = Program::compile(source)?;
    let original = program.rows;
    if (action == "verify" && (v["version"] == 3 || v["version"] == PROOF_VERSION))
        || (action != "verify" && !(action == "build" && v["format"] == "zkorchid-circuit-2"))
    {
        program.optimize();
    }

    match action {
        "check-all" => Ok(json!({"cases":program.check_all()?})),
        "check" => Ok(program.report(original)),
        "wasm" => Ok(json!({"wasm":STANDARD.encode(program.wasm())})),
        "build" => Ok(
            json!({"format":if v["format"]=="zkorchid-circuit-2"{"zkorchid-circuit-2"}else{"zkorchid-circuit-3"},"source":source,"circuit":program}),
        ),
        "prove" | "run" => {
            let inputs = v.get("inputs").unwrap_or(v);
            let raw = program.values(inputs, false)?;
            let values = program.eval(&raw)?;
            let result = values[program.output];
            if action == "run" {
                return Ok(json!({"result":result}));
            }
            let mut public = json!({});
            let mut instances = vec![];
            for (i, value) in program.inputs.iter().zip(raw) {
                if i.public {
                    public[&i.name] = json!(value);
                    instances.push(Fp::from(value))
                }
            }
            instances.push(Fp::from(result));
            let proof = program
                .prove(source, &values, &instances)
                .map_err(|_| "Proof generation failed.")?;
            Ok(
                json!({"version":PROOF_VERSION,"source":source,"public":public,"result":result,"proof":STANDARD.encode(proof)}),
            )
        }
        "verify" => {
            let binding = match v.get("version").map(Value::as_u64) {
                Some(Some(version @ (2 | 3 | PROOF_VERSION))) => Some((source, version)),
                None if legacy_source(source) => None,
                _ => return Err("Unsupported proof version.".into()),
            };
            let proof = STANDARD
                .decode(v["proof"].as_str().ok_or("Missing proof.")?)
                .map_err(|_| "Invalid proof encoding.")?;
            let mut public: Vec<Fp> = program
                .values(&v["public"], true)?
                .into_iter()
                .map(Fp::from)
                .collect();
            if binding.is_some()
                && v["public"]
                    .as_object()
                    .is_none_or(|obj| obj.len() != public.len())
            {
                return Err("Public fields do not match the program.".into());
            }
            public.push(Fp::from(
                v["result"].as_u64().ok_or("Missing public result.")?,
            ));
            let valid = program
                .verify(binding, &public, &proof)
                .map_err(|_| "Verification failed.")?;
            Ok(json!({"valid":valid}))
        }
        _ => Err("Unknown operation.".into()),
    }
}

fn legacy_source(s: &str) -> bool {
    s.strip_prefix("private x: u16;")
        .and_then(|s| s.trim_start().strip_prefix("private y: u16;"))
        .and_then(|s| s.trim_start().strip_prefix("reveal "))
        .and_then(|s| s.strip_suffix(';'))
        .is_some_and(|s| {
            s.contains('x')
                && s.contains('y')
                && s.chars().filter(|c| !c.is_whitespace()).count() <= 5
                && s.chars().all(|c| c.is_whitespace() || "xy+*".contains(c))
        })
}

#[cfg(target_arch = "wasm32")]
#[wasm_bindgen::prelude::wasm_bindgen]
pub fn execute(action: &str, request: &str) -> String {
    let result = serde_json::from_str(request)
        .map_err(|_| "Invalid JSON".to_owned())
        .and_then(|v| run(action, &v));
    result
        .unwrap_or_else(|message| json!({"error":message}))
        .to_string()
}

#[cfg(target_arch = "wasm32")]
#[wasm_bindgen::prelude::wasm_bindgen]
pub fn sha256(bytes: &[u8]) -> String {
    use sha2::{Digest, Sha256};
    format!("{:x}", Sha256::digest(bytes))
}

#[cfg(test)]
mod tests;

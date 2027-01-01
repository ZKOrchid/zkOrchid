//! Only the explicitly requested live test makes network requests. No wallet is opened.
use orchard::circuit::VerifyingKey;
use prost::Message;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{
    io::Write,
    process::{Command, Stdio},
};
use zcash_client_backend::proto::{
    compact_formats::CompactBlock,
    service::{BlockId, RawTransaction, TxFilter},
};
use zcash_primitives::transaction::{Transaction, TxVersion};
use zcash_protocol::{
    TxId,
    consensus::{BranchId, MAIN_NETWORK},
    value::BalanceError,
};

const SOURCE: &str = include_str!("../../../examples/mainnet.zko");
const REPORT: &[u8] = include_bytes!("../../../web/mainnet.json");
const FINGERPRINT: &str = "SHA256:6oM1I9gzYxRnlZJthScca0ybYiLaBqfn4fqQqEO51yg";

fn sha256(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}

fn report() -> Value {
    let r: Value = serde_json::from_slice(REPORT).unwrap();
    assert_eq!(r["network"], "zcash-mainnet");
    assert_eq!(r["invoice"]["source_sha256"], sha256(SOURCE.as_bytes()));
    let invoice = zkorchid::run("build", &json!({"source":SOURCE})).unwrap();
    assert_eq!(invoice["format"], "zkorchid-invoice-2");
    assert_eq!(invoice["zatoshis"], 500_000);
    assert_eq!(invoice["zatoshis"], r["invoice"]["amount_zatoshis"]);
    assert_eq!(
        invoice["zatoshis"],
        r["wallet_observations"]["received_zatoshis"]
    );
    r
}

#[test]
fn report_matches_invoice_source() {
    report();
}

fn signed_by_project(bytes: &[u8]) -> bool {
    let mut cmd = Command::new("ssh-keygen")
        .env("LC_ALL", "C")
        .args([
            "-Y",
            "check-novalidate",
            "-n",
            "zkorchid-mainnet",
            "-s",
            "../../web/mainnet.json.sig",
        ])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .expect("Install OpenSSH to check the project signature");
    cmd.stdin.take().unwrap().write_all(bytes).unwrap();
    let result = cmd.wait_with_output().unwrap();
    result.status.success()
        && String::from_utf8_lossy(&result.stdout)
            .split_whitespace()
            .last()
            == Some(FINGERPRINT)
}

#[test]
#[ignore = "requires OpenSSH"]
fn report_signature() {
    assert!(signed_by_project(REPORT));
    let mut changed = REPORT.to_vec();
    changed[0] ^= 1;
    assert!(!signed_by_project(&changed));
}

// One uncompressed gRPC-Web message followed by its status trailer.
fn frame(data: &[u8], flag: u8) -> (&[u8], &[u8]) {
    assert_eq!(data.first(), Some(&flag), "Unexpected gRPC-Web frame");
    let len = u32::from_be_bytes(data[1..5].try_into().unwrap()) as usize;
    data[5..]
        .split_at_checked(len)
        .expect("Truncated gRPC-Web frame")
}

fn fetch<T: Message + Default>(method: &str, request: impl Message) -> T {
    let mut cmd = Command::new("curl")
        .args([
            "-qfsS",
            "--max-time",
            "30",
            "--max-filesize",
            "4000000",
            "-H",
            "Content-Type: application/grpc-web+proto",
            "-H",
            "X-Grpc-Web: 1",
            "--data-binary",
            "@-",
        ])
        .arg(format!(
            "https://lwd.zfnd.org/cash.z.wallet.sdk.rpc.CompactTxStreamer/{method}"
        ))
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .expect("Install curl for the live check");
    let mut bytes = vec![0];
    bytes.extend((request.encoded_len() as u32).to_be_bytes());
    request.encode(&mut bytes).unwrap();
    cmd.stdin.take().unwrap().write_all(&bytes).unwrap();
    let result = cmd.wait_with_output().unwrap();
    assert!(result.status.success(), "{method} failed");
    let (payload, end) = frame(&result.stdout, 0);
    let (trailers, rest) = frame(end, 128);
    assert!(rest.is_empty());
    let mut status = std::str::from_utf8(trailers)
        .unwrap()
        .lines()
        .filter_map(|line| {
            let (name, value) = line.split_once(':')?;
            name.eq_ignore_ascii_case("grpc-status")
                .then_some(value.trim())
        });
    assert_eq!(status.next(), Some("0"), "{method} did not succeed");
    assert!(status.next().is_none());
    T::decode(payload).unwrap()
}

#[test]
#[ignore = "contacts the Zcash Foundation public mainnet lightwalletd endpoint"]
fn public_mainnet_transaction() {
    assert!(signed_by_project(REPORT));
    let r = report();
    let id = TxId::from_hex(r["transaction_id"].as_str().unwrap()).unwrap();
    let height = r["mined_height"].as_u64().unwrap();
    let block: CompactBlock = fetch(
        "GetBlock",
        BlockId {
            height,
            ..Default::default()
        },
    );
    assert_eq!(block.height, height);
    assert_eq!(block.hash().to_string(), r["block_hash"]);
    assert_eq!(
        block.vtx.iter().filter(|t| t.txid == id.as_ref()).count(),
        1
    );

    let raw: RawTransaction = fetch(
        "GetTransaction",
        TxFilter {
            hash: id.as_ref().to_vec(),
            ..Default::default()
        },
    );
    assert_eq!(raw.height, height);
    assert_eq!(sha256(&raw.data), r["serialized_transaction_sha256"]);
    let branch = BranchId::for_height(&MAIN_NETWORK, u32::try_from(height).unwrap().into());
    let mut bytes = raw.data.as_slice();
    let tx = Transaction::read(&mut bytes, branch).unwrap();
    assert!(bytes.is_empty());
    assert_eq!(tx.txid(), id);
    assert_eq!(tx.version(), TxVersion::V6);
    assert_eq!(tx.consensus_branch_id(), branch);
    assert!(tx.transparent_bundle().is_none());
    let fee = tx
        .fee_paid::<BalanceError, _>(|_| Ok(None))
        .unwrap()
        .unwrap();
    assert_eq!(fee.into_u64(), r["fee_zatoshis"]);
    let bundle = tx.ironwood_bundle().unwrap();
    let vk = VerifyingKey::build(bundle.bundle_version().circuit_version());
    bundle.verify_proof(&vk).unwrap();
    println!(
        "Block {height}, transaction {id}, fee {} zatoshis. Ironwood proof verified.",
        fee.into_u64()
    );
}

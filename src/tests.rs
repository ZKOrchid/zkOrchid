use super::*;
const THRESHOLD: &str = include_str!("../examples/threshold.zko");
const CAP: &str = include_str!("../examples/clamp.zko");

#[test]
fn statement_binds_to_names_and_public_values() {
    let mut args = json!({"source":THRESHOLD,"inputs":{"price":17,"count":23,"minimum":391}});
    let mut proof = run("prove", &args).unwrap();
    assert_eq!(proof["version"], 4);
    assert_eq!(proof["result"], 1);
    assert_eq!(proof["public"], json!({"minimum":391}));
    assert_eq!(proof.as_object().unwrap().len(), 5);
    assert_eq!(run("verify", &proof).unwrap()["valid"], true);
    proof["public"]["minimum"] = json!(390);
    assert_eq!(run("verify", &proof).unwrap()["valid"], false);
    proof["public"]["minimum"] = json!(391);
    proof["source"] = json!(THRESHOLD.replace("price", "rate"));
    assert_eq!(run("verify", &proof).unwrap()["valid"], false);
    args["inputs"]["count"] = json!(0);
    assert!(
        run("prove", &args)
            .unwrap_err()
            .contains("Assertion failed")
    );
}

#[test]
fn boolean_and_unsigned_boundaries() {
    for (source, expected) in [
        ("reveal (5 + 1) * 7;", 42),
        ("reveal 5 + 1 * 7;", 12),
        ("reveal (3 <= 2 || 7 > 4) && !(5 == 7);", 1),
        ("reveal select(true, max(3, 2), 4);", 3),
        ("reveal 0 != 0;", 0),
        ("reveal 9007199254740991 >= 9007199254740991;", 1),
        ("reveal 9007199254740991 - 9007199254740990;", 1),
        (
            "fn inc(n: u8){return n+1;} fn twice(m: u8){return inc(m)*2;} reveal twice(5);",
            12,
        ),
    ] {
        let proof = run("prove", &json!({"source":source})).unwrap();
        assert_eq!(proof["result"], expected);
        assert_eq!(run("verify", &proof).unwrap()["valid"], true);
    }
    for source in [
        "private x: u32; reveal x * x;",
        "private x: u8; private x: u16; reveal x;",
        "reveal z;",
        "reveal 3; reveal 4;",
        "reveal 1 - 2;",
        "fn f(x: u8){return x;} reveal f(256);",
        "reveal 9007199254740992;",
        "assert(2); reveal 1;",
        "reveal true && 4;",
        "reveal 16 / 2;",
        "reveal 1 ☃;",
        "reveal x(1);",
        "fn f(x: u8){return f(x);} reveal f(0);",
    ] {
        assert!(run("run", &json!({"source":source})).is_err(), "{source}")
    }
    let nested = format!("reveal {}1{};", "(".repeat(50), ")".repeat(50));
    assert!(Program::compile(&nested).is_err());
}

#[test]
fn exhaustive_check_includes_both_endpoints() {
    assert_eq!(Program::compile(CAP).unwrap().check_all().unwrap(), 65536);
    assert!(Program::compile(THRESHOLD).unwrap().check_all().is_err());
    let err = Program::compile("private a:u8; assert(a < 255); reveal a;")
        .unwrap()
        .check_all()
        .unwrap_err();
    assert!(err.contains("a=255"));
}

#[test]
fn formatting_is_stable() {
    for s in [
        THRESHOLD,
        CAP,
        "// Header\nprivate n:u8; // input\nreveal (n+1)*n;",
        "private a:bool;reveal !a;",
    ] {
        let fmt = lang::format_source(s).unwrap();
        assert_eq!(fmt, lang::format_source(&fmt).unwrap());
        assert_eq!(
            run("build", &json!({"source":s})).unwrap()["circuit"],
            run("build", &json!({"source":fmt})).unwrap()["circuit"]
        );
        if s.contains("// input") {
            assert!(fmt.contains("// input"))
        }
    }
}
#[test]
fn arithmetic() {
    let source = "private x: u16; private y: u16; reveal x + y * x;";
    let mut v = run("prove", &json!({"source":source,"x":3,"y":7})).unwrap();
    assert_eq!(v["result"], 24);
    assert!(v.get("x").is_none());
    let valid = |v: &Value| run("verify", v).unwrap()["valid"] == true;
    assert!(valid(&v));
    v["result"] = json!(25);
    assert!(!valid(&v));
    v["result"] = json!(24);
    v["source"] = json!(source.replace('+', "*"));
    assert!(!valid(&v));
    v["source"] = json!(source);
    let mut proof = STANDARD.decode(v["proof"].as_str().unwrap()).unwrap();
    proof[0] ^= 1;
    v["proof"] = json!(STANDARD.encode(proof));
    assert!(!valid(&v));
    assert!(run("prove", &json!({"source":source,"x":65536,"y":7})).is_err());
    assert!(Program::compile(&source.replace('*', "/")).is_err());
}
#[test]
fn payments() {
    let addr =
        "ztestsapling1qqqqqqqqqqqqqqqqqqcguyvaw2vjk4sdyeg0lc970u659lvhqq7t0np6hlup5lusxle75ss7jnk";
    let source = "invoice testnet { pay recipient 0.00000001 ZEC; }";
    let uri = invoice(source, addr).unwrap();
    assert_eq!(
        TransactionRequest::from_uri(&uri).unwrap().payments()[&0]
            .amount()
            .unwrap()
            .into_u64(),
        1
    );
    assert!(invoice(source, "").is_err());
    for invalid in ["0", "0.000000001", "-1", "21000001", "1e3"] {
        assert!(invoice(&source.replace("0.00000001", invalid), addr).is_err())
    }
    assert!(invoice(&source.replace("testnet", "mainnet"), addr).is_err());
}

#[test]
fn basket_constraints_and_bounds() {
    let source = include_str!("../examples/basket.zko");
    let cases: Value = serde_json::from_str(include_str!("../examples/basket.json")).unwrap();
    for case in cases.as_array().unwrap() {
        let proof = run("prove", &json!({"source":source,"inputs":case["inputs"]})).unwrap();
        assert_eq!(proof["result"], case["result"]);
        assert_eq!(run("verify", &proof).unwrap()["valid"], true);
    }
    let mut args = json!({"source":source,"inputs":cases[0]["inputs"]});
    for state in [0, 2, 3, 4] {
        args["inputs"]["rule.state"] = json!(state);
        assert!(run("prove", &args).is_err());
    }
    let money = "private amount: ZEC; reveal amount >= zec(1);";
    for n in [0u64, 99_999_999, 100_000_000, 2_100_000_000_000_000] {
        let p = run("prove", &json!({"source":money,"amount":n})).unwrap();
        assert_eq!(p["result"], u64::from(n >= 100_000_000));
        assert_eq!(run("verify", &p).unwrap()["valid"], true);
    }
    assert!(
        run(
            "run",
            &json!({"source":money,"amount":2_100_000_000_000_001u64})
        )
        .is_err()
    );
    for s in [
        "private a:[u8;2];reveal a[2];",
        "private a:[u8;0];reveal 1;",
        "for i in 0..17 {} reveal 0;",
        "let a=1; a=3; reveal a;",
        "import ../oops;\nreveal 1;",
    ] {
        assert!(Program::compile(s).is_err(), "{s}")
    }
    let formatted = lang::format_source(source).unwrap();
    assert_eq!(formatted, lang::format_source(&formatted).unwrap());
}

#[test]
fn analysis_and_lowering() {
    let s = "private x:u8; reveal (x+1)*(x+1);";
    let check = run("check", &json!({"source":s})).unwrap();
    assert!(check["saved"].as_u64().unwrap() > 0);
    let p = run("prove", &json!({"source":s,"x":3})).unwrap();
    assert_eq!(p["result"], 16);
    assert_eq!(run("verify", &p).unwrap()["valid"], true);
    let warning = run("check", &json!({"source":"private a:u8; reveal a;"})).unwrap();
    assert!(
        warning["warnings"][0]
            .as_str()
            .unwrap()
            .contains("directly")
    );
    assert_eq!(
        invoice_amount(include_str!("../examples/invoice.zko"))
            .unwrap()
            .into_u64(),
        25_000_000
    )
}

#[test]
fn earlier_proofs_still_verify_only_in_their_original_domain() {
    for bundle in [
        include_str!("../tests/proofs/v2.json"),
        include_str!("../tests/proofs/v3.json"),
    ] {
        let mut proof: Value = serde_json::from_str(bundle).unwrap();
        assert_eq!(proof["source"], THRESHOLD.trim());
        assert_eq!(run("verify", &proof).unwrap()["valid"], true);
        proof["version"] = json!(4);
        assert_eq!(run("verify", &proof).unwrap()["valid"], false);
    }
}

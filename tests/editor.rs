use serde_json::json;
use std::{
    io::Write,
    process::{Command, Stdio},
};

#[test]
fn editor_reports_and_clears_errors() {
    let mut child = Command::new(env!("CARGO_BIN_EXE_zkorchid"))
        .arg("lsp")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let mut input = child.stdin.take().unwrap();
    let doc = json!({"uri":"file:///calc.zko","text":"reveal unknown;"});
    for message in [
        json!({"id":1,"method":"initialize"}),
        json!({"method":"textDocument/didOpen","params":{"textDocument":doc}}),
        json!({"method":"textDocument/didChange","params":{"textDocument":doc,"contentChanges":[{"text":"reveal 2+3;"}]}}),
        json!({"id":2,"method":"textDocument/formatting","params":{"textDocument":doc}}),
        json!({"id":3,"method":"textDocument/completion","params":{"textDocument":doc}}),
        json!({"method":"textDocument/didChange","params":{"textDocument":doc,"contentChanges":[{"text":"const FEE:u8=1;\nprivate price:u32;\nreveal price+FEE;"}]}}),
        json!({"id":4,"method":"shutdown"}),
        json!({"method":"exit"}),
    ] {
        let text = message.to_string();
        write!(input, "Content-Length: {}\r\n\r\n{text}", text.len()).unwrap();
    }
    drop(input);
    let result = child.wait_with_output().unwrap();
    assert!(result.status.success());
    let s = String::from_utf8(result.stdout).unwrap();
    for expected in [
        "Unknown name unknown",
        "\"diagnostics\":[]",
        "reveal 2 + 3;",
        "\"label\":\"private\"",
        "\"label\":\"assert_eq\"",
        "\"label\":\"assert_neq\"",
        "\"label\":\"const\"",
        "recover price",
    ] {
        assert!(s.contains(expected));
    }
}

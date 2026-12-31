use super::{Value, json, run};
use std::{
    collections::HashMap,
    io::{self, BufRead, Write},
};

fn offset(text: &str, point: &Value) -> Option<usize> {
    let line = point["line"].as_u64()? as usize;
    let mut want = point["character"].as_u64()? as usize;
    let mut start = 0;
    for _ in 0..line {
        start += text[start..].find('\n')? + 1;
    }
    let current = text[start..].split('\n').next()?.trim_end_matches('\r');
    for (i, ch) in current.char_indices() {
        if want == 0 {
            return Some(start + i);
        }
        want = want.checked_sub(ch.len_utf16())?;
    }
    (want == 0).then_some(start + current.len())
}
fn apply_changes(original: &str, changes: &Value) -> Option<String> {
    let mut text = original.to_string();
    for change in changes.as_array()? {
        let replacement = change["text"].as_str()?;
        if let Some(range) = change.get("range") {
            let start = offset(&text, &range["start"])?;
            let end = offset(&text, &range["end"])?;
            if end < start {
                return None;
            }
            text.replace_range(start..end, replacement)
        } else {
            text = replacement.into()
        }
    }
    Some(text)
}

fn diagnostics(text: &str) -> Value {
    if text.trim().is_empty() || zkorchid::validate_module(text).is_ok() {
        return json!([]);
    }

    let message = match run("check", &json!({"source":text})) {
        Ok(report) => {
            let line = text
                .lines()
                .position(|s| s.trim_start().starts_with("reveal "))
                .unwrap_or(0);
            return Value::Array(report["warnings"].as_array().into_iter().flatten().map(|m|json!({"range":{"start":{"line":line,"character":0},"end":{"line":line,"character":6}},"severity":2,"source":"zkorchid","message":m})).collect());
        }
        Err(msg) => msg,
    };
    let mut pos = message
        .split(':')
        .map(|n| n.parse::<usize>().unwrap_or(1).saturating_sub(1));
    let line = pos.next().unwrap_or(0).min(text.matches('\n').count());
    let s = text.split('\n').nth(line).unwrap_or("");
    let byte = pos.next().unwrap_or(0).min(s.len());
    let character = s[..s.floor_char_boundary(byte)].encode_utf16().count();
    let p = json!({"line":line,"character":character});
    json!([{"range":{"start":p,"end":p},"severity":1,"source":"zkorchid","message":message}])
}

fn send(out: &mut impl Write, data: Value) -> io::Result<()> {
    let msg = data.to_string();
    write!(out, "Content-Length: {}\r\n\r\n{msg}", msg.len())?;
    out.flush()
}

pub fn serve() -> io::Result<()> {
    let mut input = io::stdin().lock();
    let mut output = io::stdout().lock();
    let mut files: HashMap<String, String> = HashMap::new();
    loop {
        let mut length = None;
        loop {
            let mut line = String::new();
            if input.read_line(&mut line)? == 0 {
                return Ok(());
            }
            if line.trim().is_empty() {
                break;
            }
            if let Some(n) = line.strip_prefix("Content-Length:") {
                length = n.trim().parse::<usize>().ok()
            }
        }
        let size = length
            .filter(|&n| n <= 1_048_576)
            .ok_or(io::ErrorKind::InvalidData)?;
        let mut bytes = vec![0; size];
        io::Read::read_exact(&mut input, &mut bytes)?;
        let m: Value = serde_json::from_slice(&bytes)?;
        let id = &m["id"];
        let args = &m["params"];
        let doc = &args["textDocument"];
        let uri = doc["uri"].as_str().unwrap_or("");
        let method = m["method"].as_str().unwrap_or("");
        let result = match method {
            "initialize" => {
                json!({"capabilities":crate::editor::capabilities(),"serverInfo":{"name":"zkorchid","version":env!("CARGO_PKG_VERSION")}})
            }
            "workspace/symbol" => {
                crate::editor::workspace(&files, args["query"].as_str().unwrap_or(""))
            }
            "textDocument/didOpen" | "textDocument/didChange" | "textDocument/didClose" => {
                let diagnostics = if method == "textDocument/didClose" {
                    files.remove(uri);
                    json!([])
                } else {
                    let text = if method == "textDocument/didOpen" {
                        doc["text"].as_str().map(str::to_owned)
                    } else {
                        apply_changes(
                            files.get(uri).map(String::as_str).unwrap_or(""),
                            &args["contentChanges"],
                        )
                    };
                    let Some(text) = text else { continue };
                    files.insert(uri.into(), text.clone());
                    let root = uri.rsplit_once('/').map(|x| x.0).unwrap_or("");
                    let expanded = zkorchid::expand(&text, |name| {
                        let src = files
                            .get(&format!("{root}/{name}.zko"))
                            .ok_or_else(|| format!("Open the {name} module beside this file."))?;
                        zkorchid::validate_module(src)?;
                        Ok(src.clone())
                    });
                    match expanded {
                        Ok(source)
                            if source != text && run("check", &json!({"source":text})).is_err() =>
                        {
                            diagnostics(&source)
                        }
                        _ => diagnostics(&text),
                    }
                };
                send(
                    &mut output,
                    json!({"jsonrpc":"2.0","method":"textDocument/publishDiagnostics","params":{"uri":uri,"diagnostics":diagnostics}}),
                )?;
                continue;
            }
            "textDocument/formatting" => {
                let text = files.get(uri).map(String::as_str).unwrap_or("");
                match run("fmt", &json!({"source":text})) {
                    Ok(output) => {
                        let end = json!({"line":text.matches('\n').count(),"character":text.rsplit('\n').next().unwrap().encode_utf16().count()});
                        json!([{"range":{"start":{"line":0,"character":0},"end":end},"newText":output["source"]}])
                    }
                    Err(_) => json!([]),
                }
            }
            "shutdown" => Value::Null,
            "exit" => return Ok(()),
            _ => {
                if !id.is_null()
                    && let Some(result) = crate::editor::request(
                        method,
                        args,
                        files.get(uri).map(String::as_str).unwrap_or(""),
                        uri,
                    )
                {
                    send(
                        &mut output,
                        json!({"jsonrpc":"2.0","id":id,"result":result}),
                    )?;
                } else if !id.is_null() {
                    send(
                        &mut output,
                        json!({"jsonrpc":"2.0","id":id,"error":{"code":-32601,"message":"Unknown method"}}),
                    )?
                }
                continue;
            }
        };
        send(
            &mut output,
            json!({"jsonrpc":"2.0","id":id,"result":result}),
        )?;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn utf16_ranges() {
        let text = "// 🌳\r\nreveal 4;";
        let edit = json!([{"range":{"start":{"line":0,"character":3},"end":{"line":0,"character":5}},"text":"tree"},{"range":{"start":{"line":1,"character":7},"end":{"line":1,"character":8}},"text":"5"}]);
        assert_eq!(apply_changes(text, &edit).unwrap(), "// tree\r\nreveal 5;");
    }
}

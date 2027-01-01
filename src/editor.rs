use serde_json::{Value, json};
use std::collections::BTreeSet;

const WORDS: &str = "private public const let mut fn return assert assert_eq assert_neq reveal bool u8 u16 u32 u52 true false min max select zats zec invoice testnet mainnet pay recipient ZEC ShieldedAddress for in struct enum import";
const TYPES: &str = "bool u8 u16 u32 u52 ZEC ShieldedAddress";
fn member(set: &str, s: &str) -> bool {
    set.split_whitespace().any(|x| x == s)
}
pub fn capabilities() -> Value {
    json!({
        "textDocumentSync":2,"selectionRangeProvider":true,"inlayHintProvider":true,"positionEncoding":"utf-16","documentFormattingProvider":true,
        "completionProvider":{"triggerCharacters":[".",":"]},"hoverProvider":true,
        "signatureHelpProvider":{"triggerCharacters":["(",","]},"definitionProvider":true,
        "declarationProvider":true,"referencesProvider":true,"documentHighlightProvider":true,
        "renameProvider":{"prepareProvider":true},"documentSymbolProvider":true,
        "workspaceSymbolProvider":true,"foldingRangeProvider":true,"codeActionProvider":true,
        "semanticTokensProvider":{"legend":{"tokenTypes":["keyword","type","function","variable","number","property","comment","enumMember"],"tokenModifiers":["declaration"]},"full":true}
    })
}

#[derive(Clone)]
struct Word<'a> {
    s: &'a str,
    line: usize,
    col: usize,
    len: usize,
    scope: usize,
    kind: usize,
    decl: bool,
}
impl Word<'_> {
    fn range(&self) -> Value {
        json!({"start":{"line":self.line,"character":self.col},"end":{"line":self.line,"character":self.col+self.len}})
    }
    fn symbol(&self) -> Value {
        json!({"name":self.s,"kind":match self.kind{1=>23,2=>12,5=>8,7=>22,_=>13},"range":self.range(),"selectionRange":self.range()})
    }
}
struct Doc<'a> {
    words: Vec<Word<'a>>,
    lines: Vec<&'a str>,
    folds: Vec<Value>,
}
impl<'a> Doc<'a> {
    fn parse(text: &'a str) -> Self {
        let lines: Vec<_> = text.split('\n').collect();
        let mut words: Vec<Word> = vec![];
        let mut stack = vec![];
        let mut folds = vec![];
        let mut scope = 0;
        let mut prev = "";
        let mut decl_block = "";
        for (line, &raw) in lines.iter().enumerate() {
            let mut rest = raw;
            while !rest.trim_start().is_empty() {
                rest = rest.trim_start();
                let c = rest.as_bytes()[0];
                let comment = rest.starts_with("//");
                let ident = c.is_ascii_alphanumeric() || c == b'_';
                let n = if comment {
                    rest.len()
                } else if ident {
                    rest.bytes()
                        .take_while(|b| b.is_ascii_alphanumeric() || *b == b'_')
                        .count()
                } else if rest.starts_with("::") {
                    2
                } else {
                    rest.chars().next().unwrap().len_utf8()
                };
                let (s, tail) = rest.split_at(n);
                if s == "{" {
                    stack.push((line, decl_block));
                    decl_block = ""
                }
                if s == "}"
                    && let Some((start, _)) = stack.pop()
                {
                    if line > start {
                        folds.push(json!({"startLine":start,"endLine":line}))
                    }
                    if stack.is_empty() {
                        scope = 0
                    }
                }
                if matches!(s, "fn" | "enum" | "struct") {
                    decl_block = s
                }
                if ident || comment {
                    let block = stack.last().map(|x| x.1).unwrap_or("");
                    let param = decl_block == "fn" && tail.trim_start().starts_with(':');
                    let field = block == "struct" && tail.trim_start().starts_with(':');
                    let variant = block == "enum";
                    let decl = param
                        || field
                        || variant
                        || matches!(
                            prev,
                            "fn" | "enum"
                                | "struct"
                                | "private"
                                | "public"
                                | "const"
                                | "mut"
                                | "for"
                        )
                        || (prev == "let" && s != "mut");
                    let kind = if comment {
                        6
                    } else if c.is_ascii_digit() {
                        4
                    } else if member(TYPES, s) || matches!(prev, "struct" | "enum") {
                        1
                    } else if member(WORDS, s) {
                        0
                    } else if prev == "fn" || tail.trim_start().starts_with('(') {
                        2
                    } else if field || prev == "." {
                        5
                    } else if variant || prev == "::" {
                        7
                    } else {
                        3
                    };
                    let col = raw[..raw.len() - rest.len()].encode_utf16().count();
                    words.push(Word {
                        s,
                        line,
                        col,
                        len: s.encode_utf16().count(),
                        scope,
                        kind,
                        decl,
                    });
                    if prev == "fn" {
                        scope = words.len()
                    }
                }
                if !comment {
                    prev = s
                }
                rest = tail;
            }
        }
        Self {
            words,
            lines,
            folds,
        }
    }
    fn here(&self, line: usize, col: usize) -> Option<&Word<'a>> {
        self.words
            .iter()
            .find(|w| w.line == line && col >= w.col && col <= w.col + w.len && w.kind != 6)
    }
    fn matching(&self, w: &Word) -> Vec<&Word<'a>> {
        self.words
            .iter()
            .filter(|v| {
                v.s == w.s
                    && (v.scope == w.scope || matches!(w.kind, 1 | 2 | 5 | 7))
                    && (v.kind == w.kind || matches!((v.kind, w.kind), (1, 3) | (3, 1)))
            })
            .collect()
    }
}

pub fn workspace(files: &std::collections::HashMap<String, String>, query: &str) -> Value {
    let mut symbols = vec![];
    for (uri, text) in files {
        let doc = Doc::parse(text);
        for word in doc.words.iter().filter(|w| w.decl && w.s.contains(query)) {
            symbols.push(json!({"name":word.s,"kind":word.symbol()["kind"],"location":{"uri":uri,"range":word.range()}}))
        }
    }
    Value::Array(symbols)
}
pub fn request(method: &str, args: &Value, text: &str, uri: &str) -> Option<Value> {
    if text.len() > 32768 {
        return Some(Value::Null);
    }
    let doc = Doc::parse(text);
    let line = args["position"]["line"].as_u64().unwrap_or(0) as usize;
    let col = args["position"]["character"].as_u64().unwrap_or(0) as usize;
    let word = doc.here(line, col);
    let refs = word.map(|w| doc.matching(w)).unwrap_or_default();
    let decl = refs.iter().find(|w| w.decl);
    let definition = |w: &&Word| json!({"uri":uri,"range":w.range()});
    let signature = |w: &Word| {
        doc.lines[w.line]
            .trim()
            .split('{')
            .next()
            .unwrap()
            .trim()
            .to_string()
    };
    Some(match method {
        "textDocument/selectionRange" => {
            let mut ranges = vec![];
            for p in args["positions"].as_array()? {
                let (l, c) = (
                    p["line"].as_u64()? as usize,
                    p["character"].as_u64()? as usize,
                );
                let end = doc.lines.get(l)?.encode_utf16().count();
                let row = json!({"range":{"start":{"line":l,"character":0},"end":{"line":l,"character":end}}});
                ranges.push(if let Some(w) = doc.here(l, c) {
                    json!({"range":w.range(),"parent":row})
                } else {
                    row
                });
            }
            Value::Array(ranges)
        }
        "textDocument/inlayHint" => {
            let mut hints = vec![];
            if let Ok(report) = crate::run("check", &json!({"source":text})) {
                for w in doc.words.iter().filter(|w| {
                    w.s == "reveal"
                        && w.line >= args["range"]["start"]["line"].as_u64().unwrap_or(0) as usize
                        && w.line
                            <= args["range"]["end"]["line"].as_u64().unwrap_or(u64::MAX) as usize
                }) {
                    let label = format!("  public result · {} rows", report["rows"]);
                    hints.push(json!({"position":{"line":w.line,"character":doc.lines[w.line].trim_end_matches('\r').encode_utf16().count()},"label":label,"paddingLeft":true}))
                }
            }
            Value::Array(hints)
        }
        "textDocument/hover" => {
            if let Some(w) = word {
                let info =
                    decl.map(|w| signature(w)).unwrap_or_else(|| {
                        match w.s{
                "private"=>"Provided by the prover. Omitted from the public input list.",
                "public"=>"Included in every proof bundle and checked by the verifier.",
                "assert"=>"Require a true condition. A false assertion prevents proving.",
                "assert_eq"=>"Require two expressions to be equal.",
                "assert_neq"=>"Require two expressions to differ.",
                "const"=>"Evaluate a typed constant before compiling the circuit.",
                "reveal"=>"Publish the result. Information about private inputs may be inferred.",
                "ZEC"=>"Zatoshis, bounded by 21 million ZEC.",
                "select"=>"select(condition, yes, no) evaluates both branches.",
                other=>other
            }.to_owned()
                    });
                json!({"contents":{"kind":"plaintext","value":info},"range":w.range()})
            } else {
                Value::Null
            }
        }
        "textDocument/definition" | "textDocument/declaration" => {
            decl.map(definition).unwrap_or(Value::Null)
        }
        "textDocument/references" => Value::Array(
            refs.iter()
                .filter(|w| !w.decl || args["context"]["includeDeclaration"] == true)
                .map(definition)
                .collect(),
        ),
        "textDocument/documentHighlight" => Value::Array(
            refs.iter()
                .map(|w| json!({"range":w.range(),"kind":if w.decl{3}else{2}}))
                .collect(),
        ),
        "textDocument/documentSymbol" => Value::Array(
            doc.words
                .iter()
                .filter(|w| w.decl)
                .map(Word::symbol)
                .collect(),
        ),
        "textDocument/foldingRange" => Value::Array(doc.folds),
        "textDocument/completion" => {
            let mut labels: BTreeSet<_> = WORDS.split_whitespace().collect();
            for w in &doc.words {
                if w.decl {
                    labels.insert(w.s);
                }
            }
            Value::Array(labels.into_iter().map(|label|{
                let declaration=doc.words.iter().find(|w|w.decl&&w.s==label);
                json!({"label":label,"kind":if member(WORDS,label){14}else if declaration.is_some_and(|w|w.kind==2){3}else{6},"detail":declaration.map(signature)})
            }).collect())
        }
        "textDocument/prepareRename" | "textDocument/rename" => {
            let Some(w) = word else {
                return Some(Value::Null);
            };
            if refs.iter().filter(|x| x.decl).count() != 1 || member(WORDS, w.s) {
                return Some(Value::Null);
            }
            if method.ends_with("prepareRename") {
                return Some(w.range());
            }
            let name = args["newName"].as_str()?;
            if !name.starts_with(|c: char| c.is_ascii_alphabetic())
                || !name.bytes().all(|x| x.is_ascii_alphanumeric() || x == b'_')
                || member(WORDS, name)
                || doc.words.iter().any(|x| x.decl && x.s == name)
            {
                return Some(Value::Null);
            }
            let edits: Vec<_> = refs
                .iter()
                .map(|w| json!({"range":w.range(),"newText":name}))
                .collect();
            json!({"changes":{(uri):edits}})
        }
        "textDocument/semanticTokens/full" => {
            let (mut prev, mut offset) = (0, 0);
            let mut tokens = vec![];
            for w in doc.words {
                if w.line != prev {
                    offset = 0
                }
                tokens.extend([
                    w.line - prev,
                    w.col - offset,
                    w.len,
                    w.kind,
                    usize::from(w.decl),
                ]);
                prev = w.line;
                offset = w.col
            }
            json!({"data":tokens})
        }
        "textDocument/signatureHelp" => {
            let current = doc.lines.get(line).copied().unwrap_or_default();
            let before =
                String::from_utf16_lossy(&current.encode_utf16().take(col).collect::<Vec<_>>());
            let Some((prefix, rest)) = before.rsplit_once('(') else {
                return Some(Value::Null);
            };
            let name = prefix
                .trim_end()
                .rsplit(|c: char| !c.is_ascii_alphanumeric() && c != '_')
                .next()
                .unwrap_or("");
            let label = match name {
                "min" | "max" | "assert_eq" | "assert_neq" => format!("{name}(left, right)"),
                "select" => "select(condition, yes, no)".into(),
                "zats" | "zec" | "assert" => format!("{name}(value)"),
                _ => doc
                    .words
                    .iter()
                    .find(|w| w.s == name && w.decl && w.kind == 2)
                    .map(signature)
                    .unwrap_or_default(),
            };
            if label.is_empty() {
                return Some(Value::Null);
            }
            let params: Vec<_> = label
                .split_once('(')
                .map(|(_, s)| {
                    s.trim_end_matches(')')
                        .split(',')
                        .filter(|x| !x.is_empty())
                        .map(|x| json!({"label":x.trim()}))
                        .collect()
                })
                .unwrap_or_default();
            json!({"signatures":[{"label":label,"parameters":params}],"activeSignature":0,"activeParameter":rest.matches(',').count()})
        }
        "textDocument/codeAction" => {
            let mut actions = Vec::new();
            let at = args["range"]["start"]["line"].as_u64().unwrap_or(0) as usize;
            for (i, s) in doc
                .lines
                .iter()
                .enumerate()
                .skip(at.saturating_sub(1))
                .take(3)
            {
                let code = s.split("//").next().unwrap().trim_end();
                if code.is_empty() || code.ends_with([';', '{', '}']) {
                    continue;
                }
                let mut candidate = doc.lines.clone();
                let replacement = format!("{code};{}", &s[code.len()..]);
                candidate[i] = &replacement;
                if crate::run("check", &json!({"source":candidate.join("\n")})).is_ok() {
                    let at = json!({"line":i,"character":code.encode_utf16().count()});
                    actions.push(json!({"title":"Insert missing semicolon","kind":"quickfix","edit":{"changes":{(uri):[{"range":{"start":at,"end":at},"newText":";"}]}}}));
                }
            }
            Value::Array(actions)
        }
        _ => return None,
    })
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn navigation_and_rename_keep_function_arguments_local() {
        let source = "fn square(price: u8) {\n    return price * price;\n}\nprivate price: u8;\nreveal square(price);";
        let args = json!({"position":{"line":4,"character":16},"newName":"quantity","context":{"includeDeclaration":true}});
        let query = |m: &str| {
            request(
                &format!("textDocument/{m}"),
                &args,
                source,
                "file:///test.zko",
            )
            .unwrap()
        };
        assert_eq!(query("definition")["range"]["start"]["line"], 3);
        assert_eq!(
            query("rename")["changes"]["file:///test.zko"]
                .as_array()
                .unwrap()
                .len(),
            2
        );
        assert_eq!(query("references").as_array().unwrap().len(), 2);
        assert_eq!(query("foldingRange")[0]["endLine"], 2);
        assert_eq!(
            query("signatureHelp")["signatures"][0]["label"],
            "fn square(price: u8)"
        );
        assert!(
            query("hover")["contents"]["value"]
                .as_str()
                .unwrap()
                .contains("private price")
        );
        assert!(
            query("semanticTokens/full")["data"]
                .as_array()
                .unwrap()
                .len()
                > 20
        );
        assert!(
            query("inlayHint")[0]["label"]
                .as_str()
                .unwrap()
                .contains("public")
        );
        assert_eq!(
            request(
                "textDocument/codeAction",
                &json!({}),
                "reveal 5",
                "file:///a"
            )
            .unwrap()[0]["title"],
            "Insert missing semicolon"
        );
    }
}

use serde::Serialize;
use serde_json::Value;
use std::collections::{HashMap, HashSet};

type Result<T> = std::result::Result<T, String>;
const MAX: u64 = (1 << 53) - 1;

#[derive(Clone, Debug, Serialize, PartialEq, Eq)]
pub struct Input {
    pub name: String,
    pub bits: u32,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub kind: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub limit: Option<u64>,
    pub public: bool,
}

#[derive(Clone, Copy, Debug, Serialize, PartialEq, Eq, Hash)]
pub enum Op {
    Input(usize),
    Constant(u64),
    Add(usize, usize),
    Mul(usize, usize),
    Quotient(usize, usize, u32),
    Sub(usize, usize, u32),
    Ge(usize, usize, u32),
    Assert(usize),
}

#[derive(Clone, Debug, Default, Serialize, PartialEq, Eq)]
pub struct Program {
    pub inputs: Vec<Input>,
    pub ops: Vec<Op>,
    pub output: usize,
    pub rows: usize,
}

impl Program {
    pub fn compile(source: &str) -> Result<Self> {
        if source.len() > 8192 {
            return Err("Source exceeds 8192 bytes.".into());
        }
        let modules = expand(source, |name| {
            Err(format!(
                "Unknown module {name}. Add a project dependency or use an installed library."
            ))
        })?;
        let mut p = Parser::new(&modules)?;
        p.compile()
            .map_err(|why| format!("{}: {why}", p.location()))
    }

    pub fn values(&self, inputs: &Value, public_only: bool) -> Result<Vec<u64>> {
        let mut values = Vec::new();
        for input in self.inputs.iter().filter(|i| !public_only || i.public) {
            let max = input.limit.unwrap_or((1u64 << input.bits) - 1);
            let value = inputs[&input.name]
                .as_u64()
                .filter(|&n| n <= max)
                .ok_or_else(|| format!("{} must be an integer from 0 to {max}.", input.name))?;
            values.push(value);
        }
        Ok(values)
    }

    pub fn eval(&self, inputs: &[u64]) -> std::result::Result<Vec<u64>, EvalError> {
        let mut values: Vec<u64> = Vec::new();
        for (index, &op) in self.ops.iter().enumerate() {
            let n = match op {
                Op::Input(i) => inputs[i],
                Op::Constant(n) => n,
                Op::Add(a, b) => values[a] + values[b],
                Op::Mul(a, b) => values[a] * values[b],
                Op::Quotient(a, b, _) => values[a]
                    .checked_div(values[b])
                    .ok_or(EvalError::DivisionByZero)?,
                Op::Sub(a, b, _) => values[a]
                    .checked_sub(values[b])
                    .ok_or(EvalError::Underflow)?,
                Op::Ge(a, b, _) => u64::from(values[a] >= values[b]),
                Op::Assert(a) => {
                    if values[a] != 1 {
                        return Err(EvalError::Assertion(index + 1));
                    }
                    1
                }
            };
            values.push(n);
        }
        Ok(values)
    }
}

#[derive(Debug)]
pub enum EvalError {
    Assertion(usize),
    Underflow,
    DivisionByZero,
}
impl EvalError {
    pub fn kind(&self) -> &'static str {
        match self {
            Self::Assertion(_) => "assertion",
            Self::Underflow => "underflow",
            Self::DivisionByZero => "division_by_zero",
        }
    }
}
impl std::fmt::Display for EvalError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Assertion(i) => write!(f, "Assertion failed at instruction {i}."),
            Self::Underflow => f.write_str("Unsigned subtraction would be negative."),
            Self::DivisionByZero => f.write_str("Division by zero."),
        }
    }
}
impl From<EvalError> for String {
    fn from(e: EvalError) -> Self {
        e.to_string()
    }
}

#[derive(Clone, Copy)]
struct Reg {
    id: usize,
    max: u64,
}

#[derive(Clone, Copy)]
struct Token<'s> {
    text: &'s str,
    line: usize,
    col: usize,
}

struct Parser<'s> {
    tokens: Vec<Token<'s>>,
    at: usize,
    vars: HashMap<&'s str, Reg>,
    constants: HashMap<&'s str, u64>,
    functions: HashMap<&'s str, (Program, Reg)>,
    program: Program,
    structs: HashMap<&'s str, Vec<(&'s str, &'s str)>>,
    enums: HashMap<&'s str, Vec<&'s str>>,
    groups: HashSet<&'s str>,
    fields: HashMap<String, Reg>,
    indices: HashMap<&'s str, usize>,
    mutable: HashSet<&'s str>,
    iterations: usize,
}

impl<'s> Parser<'s> {
    fn new(source: &'s str) -> Result<Self> {
        let mut tokens = Vec::new();
        for (line, s) in source.lines().enumerate() {
            let mut rest = s.split("//").next().unwrap();
            while !rest.trim_start().is_empty() {
                rest = rest.trim_start();
                let col = s.len() - rest.len() + 1;
                let c = rest.as_bytes()[0];
                let n = if c.is_ascii_alphanumeric() || c == b'_' {
                    rest.bytes()
                        .take_while(|x| x.is_ascii_alphanumeric() || *x == b'_')
                        .count()
                } else if ["..", "::", ">=", "<=", "==", "!=", "&&", "||"]
                    .iter()
                    .any(|op| rest.starts_with(op))
                {
                    2
                } else if b"+-*/%:;,(){}><=!.[ ]".contains(&c) {
                    1
                } else {
                    return Err(format!("{}:{col}: Unsupported character.", line + 1));
                };
                tokens.push(Token {
                    text: &rest[..n],
                    line: line + 1,
                    col,
                });
                rest = &rest[n..];
            }
        }
        tokens.push(Token {
            text: "",
            line: source.lines().count() + 1,
            col: 1,
        });
        Ok(Self {
            tokens,
            at: 0,
            vars: HashMap::new(),
            constants: HashMap::new(),
            functions: HashMap::new(),
            program: Program::default(),
            structs: HashMap::new(),
            enums: HashMap::new(),
            groups: HashSet::new(),
            fields: HashMap::new(),
            indices: HashMap::new(),
            mutable: HashSet::new(),
            iterations: 0,
        })
    }
    fn location(&self) -> String {
        let t = self.tokens[self.at];
        format!("{}:{}", t.line, t.col)
    }
    fn peek(&self) -> &'s str {
        self.tokens[self.at].text
    }
    fn eat(&mut self, s: &str) -> bool {
        if self.peek() == s {
            self.at += 1;
            true
        } else {
            false
        }
    }
    fn expect(&mut self, s: &str) -> Result<()> {
        if self.eat(s) {
            Ok(())
        } else {
            Err(format!("Expected '{s}', found '{}'.", self.peek()))
        }
    }
    fn name(&mut self) -> Result<&'s str> {
        let s = self.peek();
        if !s.starts_with(|c: char| c.is_ascii_alphabetic())
            || matches!(
                s,
                "private"
                    | "public"
                    | "let"
                    | "reveal"
                    | "fn"
                    | "return"
                    | "assert"
                    | "true"
                    | "false"
                    | "select"
                    | "min"
                    | "max"
                    | "for"
                    | "mut"
                    | "struct"
                    | "enum"
                    | "import"
                    | "in"
                    | "zec"
                    | "zats"
            )
        {
            return Err("Expected an identifier starting with a letter.".into());
        }
        if self.vars.contains_key(s)
            || self.constants.contains_key(s)
            || self.functions.contains_key(s)
            || self.groups.contains(s)
            || self.indices.contains_key(s)
        {
            return Err(format!("Duplicate declaration of {s}."));
        }
        self.at += 1;
        Ok(s)
    }
    fn emit(&mut self, op: Op, max: u64) -> Result<Reg> {
        if max > MAX {
            return Err("Expression can exceed 53 bits. Use smaller input types.".into());
        }
        let id = self.program.ops.len();
        self.program.rows += op.cost(&self.program);
        if id >= 512 || self.program.rows > 2000 {
            return Err("Circuit exceeds 512 instructions or 2000 rows.".into());
        }
        self.program.ops.push(op);
        Ok(Reg { id, max })
    }
    fn type_decl(&mut self, record: bool) -> Result<()> {
        let name = self.name()?;
        if self.scalar(name).is_ok() || self.structs.contains_key(name) {
            return Err(format!("Duplicate type {name}."));
        }
        self.expect("{")?;
        let mut fields = Vec::new();
        loop {
            let field = self.name()?;
            if fields.iter().any(|&(n, _)| n == field) {
                return Err("Duplicate field or variant.".into());
            }
            let ty = if record {
                self.expect(":")?;
                let ty = self.peek();
                self.scalar(ty)?;
                self.at += 1;
                ty
            } else {
                ""
            };
            fields.push((field, ty));
            if fields.len() > 16 {
                return Err("Types support up to 16 fields or variants.".into());
            }
            if self.eat("}") {
                break;
            }
            self.expect(",")?;
        }
        if record {
            self.structs.insert(name, fields);
        } else {
            self.enums
                .insert(name, fields.iter().map(|f| f.0).collect());
        }
        Ok(())
    }
    fn scalar(&self, ty: &str) -> Result<(u32, u64)> {
        let bits = match ty {
            "bool" => 1,
            "u8" => 8,
            "u16" => 16,
            "u32" => 32,
            "u52" => 52,
            "ZEC" => return Ok((51, 2_100_000_000_000_000)),
            _ => {
                let variants = self.enums.get(ty).ok_or_else(|| {
                    format!(
                        "Unknown scalar type {ty}. Use bool, u8, u16, u32, u52, ZEC or an enum."
                    )
                })?;
                let last = (variants.len() - 1) as u64;
                return Ok((last.max(1).ilog2() + 1, last));
            }
        };
        Ok((bits, (1 << bits) - 1))
    }
    fn leaf(&mut self, name: String, ty: &str, public: bool) -> Result<Reg> {
        let (bits, max) = self.scalar(ty)?;
        let i = self.program.inputs.len();
        if i >= 32 {
            return Err("At most 32 scalar inputs are allowed.".into());
        }
        self.program.inputs.push(Input {
            name,
            bits,
            public,
            limit: (max < (1 << bits) - 1).then_some(max),
            kind: (ty == "ZEC" || self.enums.contains_key(ty)).then(|| ty.to_owned()),
        });
        let mut reg = self.emit(Op::Input(i), (1 << bits) - 1)?;
        if max < reg.max {
            let limit = self.emit(Op::Constant(max), max)?;
            let valid = self.binary("<=", reg, limit)?;
            self.emit(Op::Assert(valid.id), 1)?;
            reg.max = max;
        }
        Ok(reg)
    }
    fn integer(&mut self) -> Result<usize> {
        if let Some(&n) = self.constants.get(self.peek()) {
            self.at += 1;
            return n.try_into().map_err(|_| "Index is too large.".into());
        }
        let n = self
            .peek()
            .parse()
            .map_err(|_| "Expected a nonnegative integer literal.")?;
        self.at += 1;
        Ok(n)
    }
    fn input(&mut self, public: bool, param: bool) -> Result<()> {
        let name = self.name()?;
        self.expect(":")?;
        let array = self.eat("[");
        let ty = self.peek();
        if ty.is_empty() {
            return Err("Missing type.".into());
        }
        self.at += 1;
        if param && (array || self.structs.contains_key(ty)) {
            return Err("Function parameters must be scalars.".into());
        }
        if array {
            self.expect(";")?;
            let length = self.integer()?;
            if !(1..=32).contains(&length) {
                return Err("Array length must be 1 to 32.".into());
            }
            self.expect("]")?;
            for i in 0..length {
                let key = format!("{name}[{i}]");
                let value = self.leaf(key.clone(), ty, public)?;
                self.fields.insert(key, value);
            }
            self.groups.insert(name);
        } else if let Some(fields) = self.structs.get(ty).cloned() {
            for (field, ty) in fields {
                let key = format!("{name}.{field}");
                let value = self.leaf(key.clone(), ty, public)?;
                self.fields.insert(key, value);
            }
            self.groups.insert(name);
        } else {
            let reg = self.leaf(name.into(), ty, public)?;
            self.vars.insert(name, reg);
        }
        Ok(())
    }
    fn definitions(&mut self) -> Result<()> {
        while matches!(self.peek(), "struct" | "enum" | "fn" | "const") {
            if self.eat("const") {
                let name = self.name()?;
                self.expect(":")?;
                let ty = self.peek();
                let (_, max) = self.scalar(ty)?;
                self.at += 1;
                self.expect("=")?;
                let expr = self.expr(0, 0)?;
                self.expect(";")?;
                let value = std::mem::take(&mut self.program).eval(&[])?[expr.id];
                if value > max {
                    return Err(format!("{name} exceeds the range of {ty}."));
                }
                self.constants.insert(name, value);
                continue;
            }
            if self.eat("struct") {
                self.type_decl(true)?;
                continue;
            }
            if self.eat("enum") {
                self.type_decl(false)?;
                continue;
            }
            self.expect("fn")?;
            let name = self.name()?;
            self.expect("(")?;
            if !self.eat(")") {
                loop {
                    self.input(false, true)?;
                    if self.eat(")") {
                        break;
                    }
                    self.expect(",")?;
                }
            }
            self.expect("{")?;
            let result = self.body("return")?;
            self.expect("}")?;
            self.functions
                .insert(name, (std::mem::take(&mut self.program), result));
            self.vars.clear();
            self.mutable.clear();
        }
        Ok(())
    }
    fn compile(&mut self) -> Result<Program> {
        self.definitions()?;
        while matches!(self.peek(), "private" | "public") {
            let public = self.peek() == "public";
            self.at += 1;
            self.input(public, false)?;
            self.expect(";")?;
        }
        let result = self.body("reveal")?;
        if !self.peek().is_empty() {
            return Err("Unexpected statement after reveal.".into());
        }
        self.program.output = result.id;
        Ok(std::mem::take(&mut self.program))
    }
    fn statements(&mut self) -> Result<()> {
        loop {
            if self.eat("let") {
                let mutable = self.eat("mut");
                let name = self.name()?;
                self.expect("=")?;
                let v = self.expr(0, 0)?;
                self.vars.insert(name, v);
                if mutable {
                    self.mutable.insert(name);
                }
            } else if matches!(self.peek(), "assert" | "assert_eq" | "assert_neq")
                && self.tokens[self.at + 1].text == "("
            {
                let assertion = self.peek();
                self.at += 1;
                self.expect("(")?;
                let mut condition = self.expr(0, 0)?;
                if assertion != "assert" {
                    self.expect(",")?;
                    let rhs = self.expr(0, 0)?;
                    condition = self.binary(
                        if assertion == "assert_eq" { "==" } else { "!=" },
                        condition,
                        rhs,
                    )?;
                }
                self.expect(")")?;
                Self::boolean(condition)?;
                self.emit(Op::Assert(condition.id), 1)?;
            } else if self.eat("for") {
                let name = self.name()?;
                self.expect("in")?;
                let start = self.integer()?;
                self.expect("..")?;
                let end = self.integer()?;
                if start >= end || end > 32 || self.indices.len() >= 4 {
                    return Err(
                        "Loops require 0 <= start < end <= 32 and at most four nested loops."
                            .into(),
                    );
                }
                self.expect("{")?;
                let body = self.at;
                let outer = self.vars.clone();
                let mutable = self.mutable.clone();
                for i in start..end {
                    if self.iterations >= 256 {
                        return Err("Loop expansion exceeds 256 iterations.".into());
                    }
                    self.iterations += 1;
                    self.at = body;
                    self.indices.insert(name, i);
                    self.statements()?;
                    self.expect("}")?;
                    self.indices.remove(name);
                    self.vars.retain(|k, _| outer.contains_key(k));
                    self.mutable.clone_from(&mutable);
                }
                continue;
            } else if self.mutable.contains(self.peek()) {
                let name = self.peek();
                self.at += 1;
                self.expect("=")?;
                let v = self.expr(0, 0)?;
                self.vars.insert(name, v);
            } else {
                break;
            }
            self.expect(";")?;
        }
        Ok(())
    }
    fn body(&mut self, end: &str) -> Result<Reg> {
        self.statements()?;
        self.expect(end)?;
        let v = self.expr(0, 0)?;
        self.expect(";")?;
        Ok(v)
    }
    fn boolean(a: Reg) -> Result<()> {
        if a.max > 1 {
            Err("Expected a boolean condition. Use a comparison.".into())
        } else {
            Ok(())
        }
    }
    fn not(&mut self, a: Reg) -> Result<Reg> {
        Self::boolean(a)?;
        let one = self.emit(Op::Constant(1), 1)?;
        self.emit(Op::Sub(one.id, a.id, 1), 1)
    }
    fn binary(&mut self, op: &str, a: Reg, b: Reg) -> Result<Reg> {
        let (x, y) = (a.id, b.id);
        let n = a.max.max(b.max).max(1).ilog2() + 1;
        match op {
            "+" => self.emit(Op::Add(x, y), a.max + b.max),
            "*" => self.emit(Op::Mul(x, y), a.max.saturating_mul(b.max)),
            "/" | "%" => {
                if b.max == 0 {
                    return Err("Division by zero.".into());
                }
                // Range-check q and r, then require a = q*b + r and r < b, which also excludes b = 0.
                let width = a.max.max(1).ilog2() + 1;
                let q = self.emit(Op::Quotient(x, y, width), a.max)?;
                let product = self.emit(Op::Mul(q.id, y), a.max)?;
                let r = self.binary("-", a, product)?;
                let valid = self.binary("<", r, b)?;
                self.emit(Op::Assert(valid.id), 1)?;
                if op == "/" {
                    Ok(q)
                } else {
                    Ok(Reg {
                        max: r.max.min(b.max - 1),
                        ..r
                    })
                }
            }
            "-" => self.emit(Op::Sub(x, y, n), a.max),
            ">=" => self.emit(Op::Ge(x, y, n), 1),
            "<=" => self.emit(Op::Ge(y, x, n), 1),
            "<" | ">" => {
                let ge = self.binary(if op == "<" { ">=" } else { "<=" }, a, b)?;
                self.not(ge)
            }
            "==" | "!=" => {
                let left = self.binary(">=", a, b)?;
                let right = self.binary("<=", a, b)?;
                let eq = self.binary("*", left, right)?;
                if op == "==" { Ok(eq) } else { self.not(eq) }
            }
            "&&" => {
                Self::boolean(a)?;
                Self::boolean(b)?;
                self.binary("*", a, b)
            }
            "||" => {
                let na = self.not(a)?;
                let nb = self.not(b)?;
                let both = self.binary("*", na, nb)?;
                self.not(both)
            }
            _ => Err("Unknown operator.".into()),
        }
    }
    fn select(&mut self, cond: Reg, a: Reg, b: Reg) -> Result<Reg> {
        let other = self.not(cond)?;
        let left = self.binary("*", cond, a)?;
        let right = self.binary("*", other, b)?;
        self.emit(Op::Add(left.id, right.id), a.max.max(b.max))
    }
    fn call(&mut self, name: &str, args: Vec<Reg>) -> Result<Reg> {
        match (name, args.as_slice()) {
            ("zats" | "zec", [v]) => {
                let factor = if name == "zec" { 100_000_000 } else { 1 };
                if v.max > 2_100_000_000_000_000 / factor {
                    return Err("Amount can exceed the ZEC supply.".into());
                }
                if factor == 1 {
                    return Ok(*v);
                }
                let mul = self.emit(Op::Constant(factor), factor)?;
                return self.binary("*", *v, mul);
            }
            ("select", [c, a, b]) => return self.select(*c, *a, *b),
            ("max" | "min", [a, b]) => {
                let c = self.binary(if name == "max" { ">=" } else { "<=" }, *a, *b)?;
                return self.select(c, *a, *b);
            }
            ("select" | "min" | "max", _) => {
                return Err(format!("Wrong argument count for {name}."));
            }
            _ => (),
        }
        let (f, result) = self
            .functions
            .get(name)
            .ok_or_else(|| format!("Unknown function {name}. Define functions before use."))?
            .clone();
        if args.len() != f.inputs.len() {
            return Err(format!("{name} expects {} arguments.", f.inputs.len()));
        }
        let mut ids: Vec<usize> = Vec::new();
        for op in f.ops {
            let remapped = match op {
                Op::Input(i) => {
                    if args[i].max >= 1 << f.inputs[i].bits {
                        return Err(format!("Argument {} may exceed its declared width.", i + 1));
                    }
                    ids.push(args[i].id);
                    continue;
                }
                Op::Constant(n) => Op::Constant(n),
                Op::Add(a, b) => Op::Add(ids[a], ids[b]),
                Op::Mul(a, b) => Op::Mul(ids[a], ids[b]),
                Op::Quotient(a, b, n) => Op::Quotient(ids[a], ids[b], n),
                Op::Ge(a, b, n) => Op::Ge(ids[a], ids[b], n),
                Op::Sub(a, b, n) => Op::Sub(ids[a], ids[b], n),
                Op::Assert(a) => Op::Assert(ids[a]),
            };
            ids.push(self.emit(remapped, 0)?.id);
        }
        Ok(Reg {
            id: ids[result.id],
            max: result.max,
        })
    }
    fn expr(&mut self, min: u8, depth: u8) -> Result<Reg> {
        if depth >= 32 {
            return Err("Expression nesting exceeds 32 levels.".into());
        }
        let token = self.peek();
        let mut a = if self.eat("(") {
            let value = self.expr(0, depth + 1)?;
            self.expect(")")?;
            value
        } else if self.eat("!") {
            let v = self.expr(6, depth + 1)?;
            self.not(v)?
        } else if self.eat("true") || self.eat("false") {
            let v = u64::from(token == "true");
            self.emit(Op::Constant(v), v)?
        } else if let Ok(n) = token.parse::<u64>() {
            self.at += 1;
            self.emit(Op::Constant(n), n)?
        } else if token.starts_with(|c: char| c.is_ascii_alphabetic()) {
            self.at += 1;
            if self.eat("::") {
                let variant = self.peek();
                let n = self
                    .enums
                    .get(token)
                    .and_then(|v| v.iter().position(|&s| s == variant))
                    .ok_or("Unknown enum variant.")? as u64;
                self.at += 1;
                self.emit(Op::Constant(n), n)?
            } else if self.eat(".") {
                let field = self.peek();
                let value = *self
                    .fields
                    .get(&format!("{token}.{field}"))
                    .ok_or("Unknown struct field.")?;
                self.at += 1;
                value
            } else if self.eat("[") {
                let index = if let Some(&i) = self.indices.get(self.peek()) {
                    self.at += 1;
                    i
                } else {
                    self.integer()?
                };
                self.expect("]")?;
                *self
                    .fields
                    .get(&format!("{token}[{index}]"))
                    .ok_or("Unknown array or index out of bounds.")?
            } else if let Some(&i) = self.indices.get(token) {
                self.emit(Op::Constant(i as u64), i as u64)?
            } else if let Some(&n) = self.constants.get(token) {
                self.emit(Op::Constant(n), n)?
            } else if self.eat("(") {
                let mut args = Vec::new();
                if !self.eat(")") {
                    loop {
                        args.push(self.expr(0, depth + 1)?);
                        if self.eat(")") {
                            break;
                        }
                        self.expect(",")?;
                    }
                }
                self.call(token, args)?
            } else {
                *self
                    .vars
                    .get(token)
                    .ok_or_else(|| format!("Unknown name {token}."))?
            }
        } else {
            return Err("Expected an expression.".into());
        };
        loop {
            let op = self.peek();
            let prec = match op {
                "||" => 1,
                "&&" => 2,
                "==" | "!=" | ">=" | "<=" | ">" | "<" => 3,
                "+" | "-" => 4,
                "*" | "/" | "%" => 5,
                _ => break,
            };
            if prec < min {
                break;
            }
            self.at += 1;
            let b = self.expr(prec + 1, depth + 1)?;
            a = self.binary(op, a, b)?;
        }
        Ok(a)
    }
}

impl Program {
    pub fn check_all(&self) -> Result<u64> {
        let bits = self.inputs.iter().map(|i| i.bits).sum::<u32>();
        if bits > 16 {
            return Err("Exhaustive checking supports up to 16 total input bits. Narrow the types or supply test cases.".into());
        }
        let count = self
            .inputs
            .iter()
            .map(|i| i.limit.map_or(1u64 << i.bits, |n| n + 1))
            .product::<u64>();
        let mut inputs = Vec::with_capacity(self.inputs.len());
        for index in 0..count {
            let mut rest = index;
            inputs.clear();
            for i in &self.inputs {
                let radix = i.limit.map_or(1u64 << i.bits, |n| n + 1);
                inputs.push(rest % radix);
                rest /= radix;
            }
            if let Err(e) = self.eval(&inputs) {
                let witness = self
                    .inputs
                    .iter()
                    .zip(&inputs)
                    .map(|(i, x)| format!("{}={x}", i.name))
                    .collect::<Vec<_>>()
                    .join(", ");
                return Err(format!("{e} Counterexample: {witness}"));
            }
        }
        Ok(count)
    }
}

pub fn format_source(source: &str) -> Result<String> {
    Program::compile(source)?;
    let p = Parser::new(source)?;
    let mut tokens = p.tokens.iter().peekable();
    let mut out = String::new();
    let mut indent: usize = 0;
    let mut prev = "";
    let mut square = false;
    for (i, line) in source.lines().enumerate() {
        let comment = line.split_once("//").map(|(_, text)| text.trim_end());
        while let Some(t) = tokens.next_if(|t| t.line == i + 1) {
            let word = t.text;
            if word == "}" {
                indent = indent.saturating_sub(4)
            }
            if out.ends_with('\n') || out.is_empty() {
                out.push_str(&" ".repeat(indent))
            } else if !matches!(word, ")" | "," | ":" | ";" | "." | "::" | ".." | "]")
                && !matches!(prev, "(" | "!" | "." | "::" | ".." | "[")
                && (word != "[" || prev == ":")
                && !(word == "("
                    && prev.starts_with(|c: char| c.is_ascii_alphabetic())
                    && !matches!(prev, "reveal" | "return"))
            {
                out.push(' ')
            }
            out.push_str(word);
            if word == "[" {
                square = true
            } else if word == "]" {
                square = false
            }
            if word == "{" {
                indent += 4
            }
            if !square
                && matches!(word, "{" | "}" | ";")
                && (comment.is_none() || tokens.peek().is_some_and(|next| next.line == i + 1))
            {
                out.push('\n');
                if word == "}" {
                    out.push('\n')
                }
            }
            prev = word;
        }
        if let Some(text) = comment {
            if out.ends_with('\n') || out.is_empty() {
                out.push_str(&" ".repeat(indent))
            } else {
                out.push(' ')
            }
            out.push_str("//");
            out.push_str(text);
            out.push('\n');
        }
    }
    let formatted = format!("{}\n", out.trim_end());
    Program::compile(&formatted)?;
    Ok(formatted)
}

impl Op {
    pub fn cost(self, p: &Program) -> usize {
        match self {
            Op::Input(i) => p.inputs[i].bits as usize,
            Op::Ge(_, _, n) => n as usize + 4,
            Op::Sub(_, _, n) => n as usize + 1,
            Op::Quotient(_, _, n) => n as usize,
            _ => 1,
        }
    }
}

pub const MODULES: [(&str, &str); 2] = [
    ("payments", include_str!("../packages/payments.zko")),
    ("ranges", include_str!("../packages/ranges.zko")),
];

pub fn expand(source: &str, resolve: impl Fn(&str) -> Result<String>) -> Result<String> {
    let mut expanded = String::new();
    let mut seen = HashSet::new();
    for line in source.split_inclusive('\n') {
        let code = line.split("//").next().unwrap().trim();
        if let Some(import) = code.strip_prefix("import ") {
            let name = import
                .strip_suffix(';')
                .ok_or("Expected a semicolon after import.")?
                .trim();
            if name.is_empty()
                || name.len() > 60
                || !name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
            {
                return Err("Invalid module name.".into());
            }
            if !seen.insert(name) {
                return Err(format!("Duplicate import {name}."));
            }
            if let Some((_, contents)) = MODULES.iter().find(|(n, _)| *n == name) {
                expanded.push_str(contents)
            } else {
                expanded.push_str(&resolve(name)?);
            }
            expanded.push('\n');
        } else {
            expanded.push_str(line)
        }
        if expanded.len() > 32768 {
            return Err("Expanded module limit exceeded.".into());
        }
    }
    Ok(expanded)
}

pub fn validate_module(src: &str) -> Result<()> {
    if src.len() > 8192
        || src.trim().is_empty()
        || src
            .lines()
            .any(|line| line.trim_start().starts_with("import "))
    {
        return Err("Modules must be self-contained and at most 8192 bytes.".into());
    }
    let mut parser = Parser::new(src)?;
    parser.definitions()?;
    if !parser.peek().is_empty() || parser.at == 0 {
        return Err("A module may only declare constants, functions, records and enums.".into());
    }
    Ok(())
}

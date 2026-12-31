use crate::lang::{Op, Program};
use serde_json::{Value, json};
use std::collections::HashMap;
use wasm_encoder::{
    BlockType, CodeSection, ExportKind, ExportSection, Function, FunctionSection, Instruction::*,
    Module, TypeSection, ValType,
};

impl Program {
    // Only merge identical, already-evaluated expressions. Keep all runtime checks.
    pub fn optimize(&mut self) {
        let mut seen = HashMap::new();
        let mut ids: Vec<usize> = Vec::new();
        let old = std::mem::take(&mut self.ops);
        for op in old {
            let op = match op {
                Op::Add(a, b) => Op::Add(ids[a], ids[b]),
                Op::Mul(a, b) => Op::Mul(ids[a], ids[b]),
                Op::Sub(a, b, n) => Op::Sub(ids[a], ids[b], n),
                Op::Ge(a, b, n) => Op::Ge(ids[a], ids[b], n),
                Op::Assert(a) => Op::Assert(ids[a]),
                other => other,
            };
            if let Some(&prev) = seen.get(&op) {
                self.rows -= op.cost(self);
                ids.push(prev);
            } else {
                let id = self.ops.len();
                self.ops.push(op);
                if !matches!(op, Op::Assert(_)) {
                    seen.insert(op, id);
                }
                ids.push(id)
            }
        }
        self.output = ids[self.output];
    }

    pub fn report(&self, original: usize) -> Value {
        let mut dependencies: Vec<u32> = vec![];
        let mut graph = vec![];
        for (i, &op) in self.ops.iter().enumerate() {
            let args = match op {
                Op::Input(_) | Op::Constant(_) => vec![],
                Op::Assert(a) => vec![a],
                Op::Add(a, b) | Op::Mul(a, b) | Op::Sub(a, b, _) | Op::Ge(a, b, _) => vec![a, b],
            };
            let mask = match op {
                Op::Input(k) if !self.inputs[k].public => 1u32 << k,
                _ => args.iter().fold(0, |m, &k| m | dependencies[k]),
            };
            dependencies.push(mask);
            graph.push(json!({"id":i,"op":op,"args":args,"private":mask!=0,"rows":op.cost(self)}));
        }
        let mut warnings = Vec::new();
        let mask = dependencies[self.output];
        if let Op::Input(k) = self.ops[self.output]
            && !self.inputs[k].public
        {
            warnings.push(format!(
                "The result directly discloses {}.",
                self.inputs[k].name
            ))
        } else if mask.count_ones() == 1 {
            let input = &self.inputs[mask.trailing_zeros() as usize];
            if input.bits <= 16 {
                warnings.push(format!("Only {} depends on a secret in the result. Its domain has at most {} possibilities.",input.name,1u64<<input.bits))
            }
        }
        let domain = (self.rows + 12).max(64).next_power_of_two();
        json!({"inputs":self.inputs,"instructions":self.ops.len(),"rows":self.rows,"saved":original-self.rows,"domain":domain,"graph":graph,"output":self.output,"warnings":warnings})
    }

    // The standalone module accepts/returns i64 and traps on any invalid witness.
    pub fn wasm(&self) -> Vec<u8> {
        let mut module = Module::new();
        let mut types = TypeSection::new();
        let n = self.inputs.len() as u32;
        types
            .ty()
            .function(vec![ValType::I64; n as usize], [ValType::I64]);
        module.section(&types);
        let mut functions = FunctionSection::new();
        functions.function(0);
        module.section(&functions);
        let mut exports = ExportSection::new();
        exports.export("run", ExportKind::Func, 0);
        module.section(&exports);
        let mut f = Function::new([(self.ops.len() as u32, ValType::I64)]);
        let get = |i: usize| LocalGet(n + i as u32);
        let trap = |f: &mut Function| {
            f.instruction(&If(BlockType::Empty))
                .instruction(&Unreachable)
                .instruction(&End);
        };
        for (i, &op) in self.ops.iter().enumerate() {
            match op {
                Op::Input(k) => {
                    f.instruction(&LocalGet(k as u32))
                        .instruction(&I64Const((1i64 << self.inputs[k].bits) - 1))
                        .instruction(&I64GtU);
                    trap(&mut f);
                    f.instruction(&LocalGet(k as u32));
                }
                Op::Constant(k) => {
                    f.instruction(&I64Const(k as i64));
                }
                Op::Assert(a) => {
                    f.instruction(&get(a))
                        .instruction(&I64Const(1))
                        .instruction(&I64Ne);
                    trap(&mut f);
                    f.instruction(&I64Const(1));
                }
                Op::Add(a, b) | Op::Mul(a, b) | Op::Sub(a, b, _) | Op::Ge(a, b, _) => {
                    if matches!(op, Op::Sub(..)) {
                        f.instruction(&get(a))
                            .instruction(&get(b))
                            .instruction(&I64LtU);
                        trap(&mut f);
                    }
                    f.instruction(&get(a)).instruction(&get(b));
                    match op {
                        Op::Add(..) => f.instruction(&I64Add),
                        Op::Mul(..) => f.instruction(&I64Mul),
                        Op::Sub(..) => f.instruction(&I64Sub),
                        _ => f.instruction(&I64GeU).instruction(&I64ExtendI32U),
                    };
                }
            }
            f.instruction(&LocalSet(n + i as u32));
        }
        f.instruction(&get(self.output)).instruction(&End);
        let mut code = CodeSection::new();
        code.function(&f);
        module.section(&code);
        module.finish()
    }
}

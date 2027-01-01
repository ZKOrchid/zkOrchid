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
                Op::Quotient(a, b, n) => Op::Quotient(ids[a], ids[b], n),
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
        let mut reversible = Vec::new();
        let mut asserted = 0;
        let private = self
            .inputs
            .iter()
            .enumerate()
            .fold(0u32, |mask, (k, input)| {
                if input.public {
                    mask
                } else {
                    mask | (1u32 << k)
                }
            });
        let mut graph = vec![];
        for (i, &op) in self.ops.iter().enumerate() {
            let args = match op {
                Op::Input(_) | Op::Constant(_) => vec![],
                Op::Assert(a) => vec![a],
                Op::Add(a, b)
                | Op::Mul(a, b)
                | Op::Quotient(a, b, _)
                | Op::Sub(a, b, _)
                | Op::Ge(a, b, _) => vec![a, b],
            };
            let mask = match op {
                Op::Input(k) => 1u32 << k,
                _ => args.iter().fold(0, |m, &k| m | dependencies[k]),
            };
            if matches!(op, Op::Assert(_)) {
                asserted |= mask;
            }
            // Follow a single secret through operations invertible from the public statement.
            let exposes = match op {
                Op::Input(k) => !self.inputs[k].public,
                Op::Add(a, b) | Op::Sub(a, b, _) => {
                    (reversible[a] && dependencies[b] & private == 0)
                        || (reversible[b] && dependencies[a] & private == 0)
                }
                Op::Mul(a, b) => {
                    (reversible[a] && matches!(self.ops[b], Op::Constant(n) if n > 0))
                        || (reversible[b] && matches!(self.ops[a], Op::Constant(n) if n > 0))
                }
                Op::Quotient(a, b, _) => reversible[a] && matches!(self.ops[b], Op::Constant(1)),
                _ => false,
            };
            reversible.push(exposes);
            dependencies.push(mask);
            graph.push(json!({"id":i,"op":op,"args":args,"private":mask & private !=0,"rows":op.cost(self)}));
        }
        let mut warnings = Vec::new();
        let result = dependencies[self.output];
        let mask = result & private;
        if let Op::Input(k) = self.ops[self.output]
            && !self.inputs[k].public
        {
            warnings.push(format!(
                "The result directly discloses {}.",
                self.inputs[k].name
            ))
        } else if mask.count_ones() == 1 {
            let input = &self.inputs[mask.trailing_zeros() as usize];
            if reversible[self.output] {
                warnings.push(format!("The public result and public inputs let a reader recover {} by reversing the arithmetic.", input.name));
            } else if input.bits <= 16 {
                warnings.push(format!("The result depends on one private input, {}. It has at most {} possible values.",input.name,1u64<<input.bits))
            }
        }
        for (k, input) in self.inputs.iter().enumerate() {
            if (result | asserted) & (1u32 << k) == 0 {
                warnings.push(format!(
                    "{} does not contribute to the result or an assertion.",
                    input.name
                ));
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
                Op::Add(a, b)
                | Op::Mul(a, b)
                | Op::Quotient(a, b, _)
                | Op::Sub(a, b, _)
                | Op::Ge(a, b, _) => {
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
                        Op::Quotient(..) => f.instruction(&I64DivU),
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

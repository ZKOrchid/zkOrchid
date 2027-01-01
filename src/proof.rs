use crate::lang::{Op, Program};
use halo2_proofs::{
    circuit::{AssignedCell, Layouter, Region, SimpleFloorPlanner, Value},
    pasta::{EqAffine, Fp},
    plonk::*,
    poly::{Rotation, commitment::Params},
    transcript::{Blake2bRead, Blake2bWrite, Challenge255, Transcript},
};
use rand_core::OsRng;
use std::{cell::RefCell, rc::Rc, sync::OnceLock};

pub const PROOF_VERSION: u64 = 4;
const SOURCE_DOMAIN: &[u8] = b"ZKOrchid-v4";

#[derive(Clone)]
struct CircuitProgram<'a> {
    program: &'a Program,
    witness: Value<&'a [u64]>,
}

// Keep one public circuit per worker. Never retain witnesses, proof bytes or verification results.
struct Prepared {
    program: Program,
    vk: Rc<VerifyingKey<EqAffine>>,
    pk: Option<Rc<ProvingKey<EqAffine>>>,
}

thread_local! {
    static PREPARED: RefCell<Option<Prepared>> = const { RefCell::new(None) };
}

impl Program {
    fn prepared<T>(
        &self,
        use_keys: impl FnOnce(&mut Prepared) -> Result<T, Error>,
    ) -> Result<T, Error> {
        PREPARED.with_borrow_mut(|slot| {
            if slot.as_ref().is_none_or(|p| p.program != *self) {
                let blank = CircuitProgram {
                    program: self,
                    witness: Value::unknown(),
                };
                let vk = keygen_vk(self.params(), &blank)?;
                *slot = Some(Prepared {
                    program: self.clone(),
                    vk: Rc::new(vk),
                    pk: None,
                });
            }
            use_keys(slot.as_mut().expect("prepared circuit"))
        })
    }

    fn params(&self) -> &'static Params<EqAffine> {
        static PARAMS: [OnceLock<Params<EqAffine>>; 6] = [const { OnceLock::new() }; 6];
        macro_rules! params {
            ($k:literal) => {
                include_bytes!(concat!(env!("OUT_DIR"), "/params-", $k, ".bin")) as &[u8]
            };
        }
        const DATA: [&[u8]; 6] = [
            params!(6),
            params!(7),
            params!(8),
            params!(9),
            params!(10),
            params!(11),
        ];
        let k = (self.rows + 12).max(64).next_power_of_two().ilog2();
        let index = k as usize - 6;
        PARAMS[index].get_or_init(|| {
            let mut data = DATA[index];
            Params::read(&mut data).expect("embedded Halo 2 parameters")
        })
    }
    pub fn prove(&self, source: &str, values: &[u64], public: &[Fp]) -> Result<Vec<u8>, Error> {
        let params = self.params();
        let circuit = CircuitProgram {
            program: self,
            witness: Value::known(values),
        };
        let pk = self.prepared(|keys| {
            if let Some(pk) = &keys.pk {
                return Ok(Rc::clone(pk));
            }
            let pk = Rc::new(keygen_pk(
                params,
                (*keys.vk).clone(),
                &circuit.without_witnesses(),
            )?);
            keys.pk = Some(Rc::clone(&pk));
            Ok(pk)
        })?;
        let mut transcript = Blake2bWrite::<_, _, Challenge255<_>>::init(vec![]);
        bind_source(&mut transcript, source, SOURCE_DOMAIN)?;
        create_proof(
            params,
            &pk,
            &[circuit],
            &[&[public]],
            OsRng,
            &mut transcript,
        )?;
        Ok(transcript.finalize())
    }
    pub fn verify(
        &self,
        binding: Option<(&str, u64)>,
        public: &[Fp],
        mut bytes: &[u8],
    ) -> Result<bool, Error> {
        let params = self.params();
        let vk = self.prepared(|keys| Ok(Rc::clone(&keys.vk)))?;
        let mut transcript = Blake2bRead::<_, _, Challenge255<_>>::init(&mut bytes);
        if let Some((source, version)) = binding {
            match version {
                PROOF_VERSION => bind_source(&mut transcript, source, SOURCE_DOMAIN)?,
                2 | 3 => {
                    // The v2/v3 BLAKE2b personalization is a fixed wire parameter (SPEC §7).
                    use base64::{Engine, engine::general_purpose::STANDARD};
                    let domain = STANDARD
                        .decode("WmVjd29vZC12Mg==")
                        .expect("fixed protocol constant");
                    bind_source(&mut transcript, source, &domain)?;
                }
                _ => return Ok(false),
            }
        }
        let ok = verify_proof(
            params,
            &vk,
            SingleVerifier::new(params),
            &[&[public]],
            &mut transcript,
        )
        .is_ok();
        Ok(ok && bytes.is_empty())
    }
}

// Bind input names, declarations and source text even when two programs yield the same gates.
fn bind_source(
    t: &mut impl Transcript<EqAffine, Challenge255<EqAffine>>,
    source: &str,
    domain: &[u8],
) -> Result<(), Error> {
    let hash = blake2b_simd::Params::new()
        .hash_length(32)
        .personal(domain)
        .hash(source.as_bytes());
    for part in hash.as_bytes().as_chunks::<8>().0 {
        t.common_scalar(Fp::from(u64::from_le_bytes(*part)))?;
    }
    Ok(())
}

type Wire = AssignedCell<Fp, Fp>;
struct Gates<'a, 'r> {
    region: &'a mut Region<'r, Fp>,
    c: &'a Config,
    row: usize,
    zero: Wire,
}
impl Gates<'_, '_> {
    fn constant(&mut self, n: u64) -> Result<Wire, Error> {
        let cell = self.region.assign_advice_from_constant(
            || "literal",
            self.c.cols[2],
            self.row,
            Fp::from(n),
        )?;
        self.row += 1;
        Ok(cell)
    }
    fn binary(&mut self, a: &Wire, b: &Wire, mul: bool) -> Result<Wire, Error> {
        let [left, right, out] = self.c.cols;
        let row = self.row;
        self.row += 1;
        a.copy_advice(|| "left", self.region, left, row)?;
        b.copy_advice(|| "right", self.region, right, row)?;
        let (u, v) = (a.value().copied(), b.value().copied());
        let (selector, value) = if mul {
            (self.c.mul, u * v)
        } else {
            (self.c.add, u + v)
        };
        selector.enable(self.region, row)?;
        self.region.assign_advice(|| "result", out, row, || value)
    }
    fn range(&mut self, value: Value<u64>, width: u32) -> Result<(Wire, Wire), Error> {
        let [a, b, out] = self.c.cols;
        let mut acc = self.zero.clone();
        let mut first = self.zero.clone();
        for k in (0..width).rev() {
            let row = self.row;
            self.row += 1;
            self.c.bit.enable(self.region, row)?;
            acc.copy_advice(|| "prefix", self.region, a, row)?;
            let bit = value.map(|v| Fp::from((v >> k) & 1));
            let digit = self.region.assign_advice(|| "digit", b, row, || bit)?;
            if k == width - 1 {
                first = digit
            }
            let next = acc.value().copied().map(|v| v + v) + bit;
            acc = self.region.assign_advice(|| "prefix", out, row, || next)?;
        }
        Ok((acc, first))
    }
}
#[derive(Clone, Debug)]
pub struct Config {
    cols: [Column<Advice>; 3],
    output: Column<Instance>,
    bit: Selector,
    add: Selector,
    mul: Selector,
}
impl Circuit<Fp> for CircuitProgram<'_> {
    type Config = Config;
    type FloorPlanner = SimpleFloorPlanner;
    fn without_witnesses(&self) -> Self {
        Self {
            program: self.program,
            witness: Value::unknown(),
        }
    }
    fn configure(meta: &mut ConstraintSystem<Fp>) -> Config {
        let cols = std::array::from_fn(|_| meta.advice_column());
        for col in cols {
            meta.enable_equality(col);
        }
        let zero = meta.fixed_column();
        meta.enable_constant(zero);
        let output = meta.instance_column();
        meta.enable_equality(output);
        let [bit, add, mul] = std::array::from_fn(|_| meta.selector());
        meta.create_gate("binary digit", |m| {
            let [a, b, c] = cols.map(|col| m.query_advice(col, Rotation::cur()));
            let q = m.query_selector(bit);
            vec![
                q.clone() * b.clone() * (b.clone() - Expression::Constant(Fp::one())),
                q * (a.clone() + a + b - c),
            ]
        });
        meta.create_gate("arithmetic", |m| {
            let [a, b, c] = cols.map(|col| m.query_advice(col, Rotation::cur()));
            vec![
                m.query_selector(add) * (a.clone() + b.clone() - c.clone()),
                m.query_selector(mul) * (a * b - c),
            ]
        });
        Config {
            cols,
            output,
            bit,
            add,
            mul,
        }
    }
    fn synthesize(&self, c: Config, mut l: impl Layouter<Fp>) -> Result<(), Error> {
        let outputs = l.assign_region(
            || "program",
            |mut region| {
                let zero =
                    region.assign_advice_from_constant(|| "zero", c.cols[2], 0, Fp::zero())?;
                let mut gates = Gates {
                    region: &mut region,
                    c: &c,
                    row: 1,
                    zero,
                };
                let mut wires: Vec<Wire> = Vec::new();
                let mut outputs = Vec::new();
                for (i, &op) in self.program.ops.iter().enumerate() {
                    let wire = match op {
                        Op::Input(idx) => {
                            let input = &self.program.inputs[idx];
                            let (cell, _) = gates.range(self.witness.map(|w| w[i]), input.bits)?;
                            if input.public {
                                outputs.push(cell.cell())
                            }
                            cell
                        }
                        Op::Constant(n) => gates.constant(n)?,
                        Op::Quotient(_, _, n) => gates.range(self.witness.map(|w| w[i]), n)?.0,
                        Op::Add(a, b) | Op::Mul(a, b) => {
                            gates.binary(&wires[a], &wires[b], matches!(op, Op::Mul(..)))?
                        }
                        Op::Sub(a, b, n) => {
                            let (difference, _) = gates.range(self.witness.map(|w| w[i]), n)?;
                            let sum = gates.binary(&wires[b], &difference, false)?;
                            gates.region.constrain_equal(sum.cell(), wires[a].cell())?;
                            difference
                        }
                        Op::Ge(a, b, n) => {
                            // With both operands below 2^n, the top bit of 2^n + a - b equals a >= b.
                            let bias = 1u64 << n;
                            let base = gates.constant(bias)?;
                            let lhs = gates.binary(&base, &wires[a], false)?;
                            let (delta, top) =
                                gates.range(self.witness.map(|w| bias + w[a] - w[b]), n + 1)?;
                            let rhs = gates.binary(&delta, &wires[b], false)?;
                            gates.region.constrain_equal(lhs.cell(), rhs.cell())?;
                            top
                        }
                        Op::Assert(a) => {
                            gates
                                .region
                                .constrain_constant(wires[a].cell(), Fp::one())?;
                            wires[a].clone()
                        }
                    };
                    wires.push(wire);
                }
                outputs.push(wires[self.program.output].cell());
                Ok(outputs)
            },
        )?;
        for (i, cell) in outputs.into_iter().enumerate() {
            l.constrain_instance(cell, c.output, i)?
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use halo2_proofs::dev::MockProver;

    #[test]
    fn quotient_and_remainder_are_constrained() {
        for (operator, answer) in [("/", 3), ("%", 2)] {
            let src = format!("private a:u8; public b:u8; reveal a {operator} b;");
            let mut p = Program::compile(&src).unwrap();
            p.optimize();
            let values = p.eval(&[17, 5]).unwrap();
            let check = |result: u64| {
                let c = CircuitProgram {
                    program: &p,
                    witness: Value::known(&values),
                };
                MockProver::run(7, &c, vec![vec![Fp::from(5), Fp::from(result)]])
                    .unwrap()
                    .verify()
                    .is_ok()
            };
            assert!(check(answer));
            assert!(!check(answer + 1));
        }
    }

    #[test]
    fn constraints_enforce_assertions_and_public_inputs() {
        let p =
            Program::compile("private a:u8; public b:u8; assert(a >= b); reveal a - b;").unwrap();
        let valid = p.eval(&[255, 254]).unwrap();
        let satisfies = |values: &[u64], b: u64, r: u64| {
            let c = CircuitProgram {
                program: &p,
                witness: Value::known(values),
            };
            MockProver::run(7, &c, vec![vec![Fp::from(b), Fp::from(r)]])
                .unwrap()
                .verify()
                .is_ok()
        };
        assert!(satisfies(&valid, 254, 1));
        assert!(!satisfies(&valid, 253, 1));
        assert!(!satisfies(&valid, 254, 0));
        let p = Program::compile("private n:u8; assert(n > 10); reveal n;").unwrap();
        let mut w = p.eval(&[11]).unwrap();
        w[0] = 9;
        let c = CircuitProgram {
            program: &p,
            witness: Value::known(&w),
        };
        assert!(
            MockProver::run(7, &c, vec![vec![Fp::from(9)]])
                .unwrap()
                .verify()
                .is_err()
        );
    }
}

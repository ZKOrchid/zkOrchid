import assert from "node:assert/strict";
import {readFileSync} from "node:fs";
import {createRuntime} from "../target/sdk-test/js/index.mjs";

const zko = await createRuntime(readFileSync("target/sdk-test/js/zkorchid_bg.wasm"));
const median = values => Math.round(values.sort((a,b) => a-b)[Math.floor(values.length/2)] * 10) / 10;
const rows = [];
for (const name of ["threshold", "basket", "split", "sum32"]) {
  const large = name === "sum32";
  const source = large
    ? "private v:[u32;32]; let mut sum=0; for i in 0..32 { sum=sum+v[i]; } reveal sum;"
    : readFileSync("examples/" + name + ".zko","utf8");
  const {inputs, result} = large
    ? {inputs:Object.fromEntries(Array.from({length:32}, (_,i)=>["v["+i+"]",i])), result:496}
    : JSON.parse(readFileSync("examples/" + name + ".json","utf8"))[0];
  const expected = Object.fromEntries(zko.check(source).inputs.filter(i=>i.public).map(i=>[i.name,inputs[i.name]]));
  const prove = [], verify = [];
  let bytes, firstProofMs, previous;
  for (let i=0; i<=5; i++) {
    const start = performance.now();
    const proof = zko.prove(source,inputs);
    const made = performance.now();
    assert.equal(zko.verifyPolicy(proof,source,{public:expected,result}),true);
    const done = performance.now();
    assert.notEqual(proof.proof, previous);
    previous = proof.proof;
    bytes = Buffer.from(proof.proof,"base64").length;
    if (!i) firstProofMs = Math.round((made-start)*10)/10;
    if (i) {
      prove.push(made-start);
      verify.push(done-made);
    }
  }
  rows.push({name, rows:zko.check(source).rows, bytes, firstProofMs, proveMs:median(prove), verifyPolicyMs:median(verify)});
}
console.log(JSON.stringify({node:process.version, arch:process.arch, runtime:"Wasm", warmup:1, samples:5, medians:rows}, null, 2));

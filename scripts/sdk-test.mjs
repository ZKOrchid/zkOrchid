import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
import {createHash} from 'node:crypto';
import {sha256} from '../target/sdk-test/js/zkorchid.js';
import {execFileSync} from 'node:child_process';
import {createRuntime} from '../target/sdk-test/js/index.mjs';
const zko=await createRuntime(readFileSync('target/sdk-test/js/zkorchid_bg.wasm'));
const bytes=readFileSync('target/sdk-test/js/zkorchid_bg.wasm');
assert.equal(sha256(bytes),createHash('sha256').update(bytes).digest('hex'));
for (const example of ['threshold','basket']) {
 const source=readFileSync('examples/'+example+'.zko','utf8');
 const cases=JSON.parse(readFileSync('examples/'+example+'.json','utf8'));
 const {instance}=await WebAssembly.instantiate(zko.wasm(source));
 const {inputs}=zko.check(source);
 for(const row of cases) {
   assert.equal(zko.run(source,row.inputs),row.result);
   assert.equal(instance.exports.run(...inputs.map(i=>BigInt(row.inputs[i.name]))),BigInt(row.result));
 }
 const proof=zko.prove(source,cases[0].inputs);
 assert.ok(zko.verify(proof,source));
 assert.equal(zko.verify(proof,source+' // changed'),false);
 const native=execFileSync('target/release/zkorchid',['verify'],{input:JSON.stringify(proof)});
 assert.equal(JSON.parse(native).valid,true);
 const bundle=execFileSync('target/release/zkorchid',['prove','examples/'+example+'.zko'],{input:JSON.stringify(cases[0].inputs)});
 assert.ok(zko.verify(JSON.parse(bundle),source));
}
const {instance}=await WebAssembly.instantiate(zko.wasm('private x:u8; assert(x>0); reveal x-1;'));
for(const n of [-1n,0n,256n]) assert.throws(()=>instance.exports.run(n),WebAssembly.RuntimeError);
assert.equal(instance.exports.run(255n),254n);
console.log('Cross-runtime proof and Wasm evaluator checks passed.');

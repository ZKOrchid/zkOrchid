import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
import {createHash} from 'node:crypto';
import {sha256} from '../target/sdk-test/js/zkorchid.js';
import {execFileSync} from 'node:child_process';
import {createRuntime} from '../target/sdk-test/js/index.mjs';
const zko=await createRuntime(readFileSync('target/sdk-test/js/zkorchid_bg.wasm'));
const bytes=readFileSync('target/sdk-test/js/zkorchid_bg.wasm');
assert.equal(sha256(bytes),createHash('sha256').update(bytes).digest('hex'));
for (const example of ['threshold','basket','split']) {
 const source=readFileSync('examples/'+example+'.zko','utf8');
 const cases=JSON.parse(readFileSync('examples/'+example+'.json','utf8'));
 const {instance}=await WebAssembly.instantiate(zko.wasm(source));
 const {inputs}=zko.check(source);
 for(const row of cases) {
   if (row.should_fail) {
     assert.throws(()=>zko.run(source,row.inputs), /Assertion failed/);
     assert.throws(()=>instance.exports.run(...inputs.map(i=>BigInt(row.inputs[i.name]))),WebAssembly.RuntimeError);
     continue;
   }
   assert.equal(zko.run(source,row.inputs),row.result);
   assert.equal(instance.exports.run(...inputs.map(i=>BigInt(row.inputs[i.name]))),BigInt(row.result));
 }
 const proof=zko.prove(source,cases[0].inputs);
 assert.ok(zko.verify(proof,source));
 assert.ok(zko.verifyPolicy(proof,source,{public:proof.public,result:cases[0].result}));
 assert.equal(zko.verifyPolicy(proof,source,{public:proof.public,result:cases[0].result+1}),false);
 assert.equal(zko.verify(proof,source+' // changed'),false);
 const native=execFileSync('target/release/zkorchid',['verify'],{input:JSON.stringify(proof)});
 assert.equal(JSON.parse(native).valid,true);
 const bundle=execFileSync('target/release/zkorchid',['prove','examples/'+example+'.zko'],{input:JSON.stringify(cases[0].inputs)});
 assert.ok(zko.verify(JSON.parse(bundle),source));
}
const {instance}=await WebAssembly.instantiate(zko.wasm('private x:u8; assert(x>0); reveal x-1;'));
for(const n of [-1n,0n,256n]) assert.throws(()=>instance.exports.run(n),WebAssembly.RuntimeError);
assert.equal(instance.exports.run(255n),254n);
const arithmetic=await WebAssembly.instantiate(zko.wasm('private a:u8; public b:u8; reveal a/b*256+a%b;'));
for (let a=0n;a<=255n;a++) {
 assert.throws(()=>arithmetic.instance.exports.run(a,0n),WebAssembly.RuntimeError);
 for(let b=1n;b<=255n;b++) assert.equal(arithmetic.instance.exports.run(a,b),a/b*256n+a%b);
}
const split=readFileSync('examples/split.zko','utf8');
const {inputs}=JSON.parse(readFileSync('examples/split.json','utf8'))[0];
const policy=JSON.parse(readFileSync('examples/split-policy.json','utf8'));
const recipient='ztestsapling1qqqqqqqqqqqqqqqqqqcguyvaw2vjk4sdyeg0lc970u659lvhqq7t0np6hlup5lusxle75ss7jnk';
const issuer=()=>crypto.subtle.generateKey('Ed25519',false,['sign','verify']);
const {privateKey,publicKey}=await issuer();
const challenge=()=>Buffer.from(crypto.getRandomValues(new Uint8Array(32))).toString('hex');
const nonce=challenge();
const receipt=await zko.issueReceipt(split,inputs,recipient,nonce,privateKey);
const uri=await zko.verifyReceipt(receipt,split,policy,recipient,nonce,publicKey);
assert.equal(uri,zko.invoice('invoice testnet { pay recipient 0.0025 ZEC; }',recipient));
assert.equal(JSON.stringify(receipt.bundle.public).includes('costs'),false);
await assert.rejects(zko.verifyReceipt(receipt,split,policy,recipient,challenge(),publicKey));
await assert.rejects(zko.verifyReceipt(receipt,split,policy,recipient,nonce,(await issuer()).publicKey));
await assert.rejects(zko.verifyReceipt(receipt,split,{...policy,result:1},recipient,nonce,publicKey));
await assert.rejects(zko.verifyReceipt(receipt,split,policy,'invalid',nonce,publicKey));
const outstanding = new Set([nonce]);
const accept = (key) => zko.verifyReceiptOnce(receipt,split,policy,recipient,nonce,key,
  async issued => outstanding.delete(issued));
await assert.rejects(accept((await issuer()).publicKey), /trusted issuer/);
assert.equal(outstanding.size,1);
const attempts = await Promise.allSettled([accept(publicKey),accept(publicKey)]);
assert.deepEqual(attempts.filter(a=>a.status==="fulfilled").map(a=>a.value),[uri]);
await assert.rejects(accept(publicKey), /previously used/);
console.log('Cross-runtime proofs, Wasm arithmetic and signed testnet receipt checks passed.');

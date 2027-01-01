type Inputs = Record<string, number>;
type Proof = {source:string, public:Inputs, result:number, proof:string, version:number};
type Policy = {public:Inputs, result:number};
type Receipt = {bundle:Proof, signature:string};
export function createRuntime(wasm?: BufferSource): Promise<{
  check(source:string):{inputs:Array<{name:string,bits:number,public:boolean,kind?:string}>,rows:number,domain:number,warnings:string[]};
  run(source:string,inputs:Inputs):number;
  prove(source:string,inputs:Inputs):Proof;
  verify(proof:Proof,expectedSource:string):boolean;
  verifyPolicy(proof:Proof,expectedSource:string,policy:Policy):boolean;
  issueReceipt(source:string,inputs:Inputs,recipient:string,challenge:string,issuerKey:CryptoKey):Promise<Receipt>;
  verifyReceipt(receipt:Receipt,expectedSource:string,policy:Policy,recipient:string,challenge:string,publicKey:CryptoKey):Promise<string>;
  verifyReceiptOnce(receipt:Receipt,expectedSource:string,policy:Policy,recipient:string,challenge:string,publicKey:CryptoKey,consume:(value:string)=>boolean|Promise<boolean>):Promise<string>;
  invoiceMainnet(source:string,recipient:string):string;
  invoice(source:string,recipient:string):string;
  wasm(source:string):Uint8Array;
}>;

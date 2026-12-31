type Inputs = Record<string, number>;
type Proof = {source:string, public:Inputs, result:number, proof:string, version:number};
export function createRuntime(wasm?: BufferSource): Promise<{
  check(source:string):{inputs:Array<{name:string,bits:number,public:boolean,kind?:string}>,rows:number,domain:number,warnings:string[]};
  run(source:string,inputs:Inputs):number;
  prove(source:string,inputs:Inputs):Proof;
  verify(proof:Proof,expectedSource:string):boolean;
  invoice(source:string,recipient:string):string;
  wasm(source:string):Uint8Array;
}>;

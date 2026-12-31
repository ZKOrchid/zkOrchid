import init, { execute } from "./zkorchid.js";
export async function createRuntime(wasm) {
  await init(wasm ? { module_or_path: wasm } : undefined);
  function call(op, args) {
    const result = JSON.parse(execute(op, JSON.stringify(args)));
    if (result.error) throw new Error(result.error);
    return result;
  }
  return {
    check: (source) => call("check", { source }),
    run: (source, inputs) => call("run", { source, inputs }).result,
    prove: (source, inputs) => call("prove", { source, inputs }),
    verify: (proof, source) =>
      proof.source === source.trim() && call("verify", proof).valid,
    invoice: (source, recipient) => call("invoice", { source, recipient }).uri,
    wasm: (source) =>
      Uint8Array.from(atob(call("wasm", { source }).wasm), (c) =>
        c.charCodeAt(0),
      ),
  };
}

import init, { execute } from "./zkorchid.js";

function receiptMessage(bundle, uri, challenge) {
  if (typeof challenge !== "string" || !/^[a-f0-9]{64}$/.test(challenge))
    throw Error("Supply a fresh 32 byte challenge as lowercase hex.");
  // The proof binds the program, public inputs and result. Bind the requested destination separately.
  return new TextEncoder().encode(JSON.stringify(["zkOrchid/testnet-receipt/v1", challenge, uri, bundle.proof]));
}

export async function createRuntime(wasm) {
  await init(wasm ? { module_or_path: wasm } : undefined);
  function call(op, args) {
    const result = JSON.parse(execute(op, JSON.stringify(args)));
    if (result.error) throw new Error(result.error);
    return result;
  }
  const verifyPolicy = (bundle, source, policy) =>
    call("verify-policy", { bundle, source, policy }).accepted === true;
  function receiptUri(zatoshis, recipient) {
    if (!Number.isSafeInteger(zatoshis) || zatoshis <= 0)
      throw Error("A payment request requires a positive amount in zatoshis.");
    const digits = String(zatoshis).padStart(9, "0");
    const amount = digits.slice(0, -8) + "." + digits.slice(-8);
    const source = "invoice testnet { pay recipient " + amount + " ZEC; }";
    return call("invoice", { source, recipient }).uri;
  }
  async function verifyReceipt(receipt, source, policy, recipient, challenge, publicKey) {
    const { bundle, signature } = receipt;
    if (typeof signature !== "string" || signature.length !== 88)
      throw Error("Invalid receipt signature.");
    const uri = receiptUri(policy.result, recipient);
    const message = receiptMessage(bundle, uri, challenge);
    const bytes = Uint8Array.from(atob(signature), c => c.charCodeAt(0));
    if (!verifyPolicy(bundle, source, policy) ||
        !await crypto.subtle.verify("Ed25519", publicKey, bytes, message))
      throw Error("Receipt did not match the trusted issuer and request.");
    return uri;
  }
  return {
    check: (source) => call("check", { source }),
    run: (source, inputs) => call("run", { source, inputs }).result,
    prove: (source, inputs) => call("prove", { source, inputs }),
    verify: (proof, source) =>
      proof.source === source.trim() && call("verify", proof).valid,
    verifyPolicy,
    async issueReceipt(source, inputs, recipient, challenge, issuerKey) {
      const bundle = call("prove", { source, inputs });
      const uri = receiptUri(bundle.result, recipient);
      const message = receiptMessage(bundle, uri, challenge);
      const bytes = await crypto.subtle.sign("Ed25519", issuerKey, message);
      return { bundle, signature: btoa(String.fromCharCode(...new Uint8Array(bytes))) };
    },
    verifyReceipt,
    async verifyReceiptOnce(receipt, source, policy, recipient, challenge, publicKey, consume) {
      const uri = await verifyReceipt(receipt, source, policy, recipient, challenge, publicKey);
      if (await consume(challenge) !== true)
        throw Error("Unknown, expired or previously used challenge.");
      return uri;
    },
    invoiceMainnet: (source, recipient) => call("invoice-mainnet", { source, recipient }).uri,
    invoice: (source, recipient) => call("invoice", { source, recipient }).uri,
    wasm: (source) =>
      Uint8Array.from(atob(call("wasm", { source }).wasm), (c) =>
        c.charCodeAt(0),
      ),
  };
}

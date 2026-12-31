import init, { execute, sha256 } from "/runtime/zkorchid.js";
const ready = init();
self.onmessage = async ({ data: { id, action, payload } }) => {
  try {
    await ready;
    if (action === "proofHash") {
      const bytes = Uint8Array.from(atob(payload), c => c.charCodeAt(0));
      postMessage({ id, data: { hash: sha256(bytes) } });
      return;
    }
    postMessage({
      id,
      data: JSON.parse(execute(action, JSON.stringify(payload))),
    });
  } catch {
    postMessage({
      id,
      data: {
        error:
          "The WebAssembly runtime stopped. Reload the playground and retry.",
      },
    });
  }
};

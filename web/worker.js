import init, { execute } from "/runtime/zkorchid.js";
const ready = init();
self.onmessage = async ({ data: { id, action, payload } }) => {
  try {
    await ready;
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

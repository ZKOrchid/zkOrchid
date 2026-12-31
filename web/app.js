const $ = (id) => document.getElementById(id);
const looks = $("looks");
if (looks && new URLSearchParams(location.search).has("look")) {
  const buttons = [...looks.querySelectorAll("button")];
  function selectLook(active) {
    const id = buttons.indexOf(active) + 1;
    looks.closest(".hero").dataset.look = id;
    looks.querySelector("output").value = active.getAttribute("aria-label").slice(3);
    buttons.forEach((button) => button.setAttribute("aria-pressed", button === active));
    const address = new URL(location.href);
    address.searchParams.set("look", id);
    history.replaceState(null, "", address);
  }
  buttons.forEach((button) => button.addEventListener("click", () => selectLook(button)));
  selectLook(buttons[Number(new URLSearchParams(location.search).get("look")) - 1] || buttons[0]);
  looks.hidden = false;
}
const sources = {
  threshold: "",
  product: "private x: u16;\nprivate y: u16;\n\nreveal x * y;",
  limits:
    "private age: u8;\npublic lower: u8;\npublic upper: u8;\n\nassert(lower <= upper);\nlet inRange = age >= lower && age <= upper;\nreveal inRange;",
  invoice:
    "invoice testnet {\n    recipient: ShieldedAddress;\n    pay recipient 0.25 ZEC;\n}",
  verify: "",
};
const initial = {
  threshold: { price: 17, count: 23, minimum: 391 },
  basket: {
    "amounts[0]": 250000,
    "amounts[1]": 500000,
    "amounts[2]": 250000,
    "rule.minimum": 1000000,
    "rule.state": 1,
  },
  clamp: { amount: 120, limit: 100 },
  product: { x: 17, y: 23 },
  limits: { age: 25, lower: 18, upper: 35 },
};
const labels = {
  prove: "Generate proof →",
  verify: "Verify proof →",
  invoice: "Create payment request →",
};
const key = () => (view === "prove" ? $("program").value : view);
let view = "prove",
  bundle,
  url,
  revision = 0,
  timer,
  compiled = "",
  summary = "";
const worker = new Worker("/worker.js", { type: "module" });
let nextId = 0;
const tasks = new Map();
worker.onmessage = ({ data: { id, data } }) => {
  const task = tasks.get(id);
  tasks.delete(id);
  if (data.error) task.reject(Error(data.error));
  else task.resolve(data);
};
worker.onerror = () => {
  for (const task of tasks.values())
    task.reject(Error("Runtime unavailable. Reload this page."));
  tasks.clear();
};
function reset(message = summary) {
  revision++;
  $("run").disabled = $("evaluate").disabled = false;
  $("status").textContent = message;
  $("links").replaceChildren();
  if (url) URL.revokeObjectURL(url);
  $("lines").textContent = $("source")
    .value.split("\n")
    .map((_, i) => i + 1)
    .join("\n");
  $("lines").scrollTop = $("source").scrollTop;
}
$("source").onscroll = () => {
  $("lines").scrollTop = $("source").scrollTop;
};
function request(action, payload) {
  return new Promise((resolve, reject) => {
    const id = ++nextId;
    tasks.set(id, { resolve, reject });
    worker.postMessage({ action, payload, id });
  });
}
function inspect(data) {
  $("inspector").hidden = false;
  $("cost").textContent =
    data.rows +
    " estimated rows · " +
    data.domain +
    " domain rows · " +
    data.saved +
    " rows saved";
  $("warning").textContent = data.warnings.join(" ");
  $("warning").hidden = !data.warnings.length;
  const wires = $("wires");
  wires.replaceChildren();
  for (const node of data.graph) {
    const [op, arg] = Object.entries(node.op)[0];
    const row = document.createElement("button");
    row.className = "wire";
    row.type = "button";
    row.id = "gate-" + node.id;
    const label =
      op === "Input"
        ? data.inputs[arg].name
        : op === "Constant"
          ? "Constant " + arg
          : op;
    const title = document.createElement("span");
    title.textContent =
      "#" +
      node.id +
      "  " +
      label +
      (node.id === data.output ? " ↗ result" : "");
    const refs = document.createElement("span");
    refs.textContent = node.args.length
      ? node.args
          .map((n) => "#" + n)
          .join(" + ")
          .replace(" + ", ", ")
      : node.private
        ? "private"
        : op === "Constant"
          ? "fixed"
          : "public";
    const bar = document.createElement("progress");
    bar.max = 56;
    bar.value = node.rows;
    bar.setAttribute("aria-label", node.rows + " estimated rows");
    const count = document.createElement("span");
    count.textContent = node.rows;
    row.append(title, refs, bar, count);
    row.onclick = () => {
      const parents = new Set(node.args);
      for (let n = node.id - 1; n >= 0; n--)
        if (parents.has(n))
          for (const parent of data.graph[n].args) parents.add(parent);
      for (const other of data.graph) {
        const gate = $("gate-" + other.id);
        gate.classList.toggle("depends", parents.has(other.id));
        gate.classList.toggle("active", other.id === node.id);
      }
      $("trace").textContent =
        label +
        " · " +
        (node.private ? "depends on private inputs" : "public or constant") +
        " · " +
        parents.size +
        " upstream instructions";
    };
    wires.append(row);
  }
  $("gate-" + data.output).click();
}
function field(name, published, bits, value, kind, limit) {
  const label = document.createElement("label");
  label.textContent = name;
  const meta = document.createElement("small");
  const type =
    kind === "ZEC"
      ? "ZEC in zatoshis"
      : kind || (bits === 1 ? "bool" : "u" + bits);
  meta.textContent = (published ? "public" : "private") + " · " + type;
  if (published) meta.className = "published";
  const input = document.createElement("input");
  Object.assign(input, {
    type: "number",
    min: "0",
    max: String(limit ?? 2 ** bits - 1),
    value: value ?? "",
    autocomplete: "off",
    name,
  });
  input.dataset.scope = meta.textContent;
  label.append(meta, input);
  return label;
}
function values(id) {
  return Object.fromEntries(
    [...$(id).querySelectorAll("input")].map((input) => [
      input.name,
      input.valueAsNumber,
    ]),
  );
}
async function check() {
  const source = $("source").value;
  const id = revision;
  try {
    const data = await request("check", { source });
    if (view !== "prove" || source !== $("source").value || id !== revision)
      return;
    if (!data.inputs) throw Error("Use the Invoice tab for payment programs.");
    const old = [...$("fields").querySelectorAll("input")];
    $("fields").replaceChildren(
      ...data.inputs.map(({ name, bits, public: published, kind, limit }) => {
        const label = field(name, published, bits, "", kind, limit);
        const input = label.querySelector("input");
        const prev = old.find(
          (i) => i.name === name && i.dataset.scope === input.dataset.scope,
        );
        if (prev) input.value = prev.value;
        else if (!old.length && Object.hasOwn(initial[key()] || {}, name))
          input.value = initial[key()][name];
        return label;
      }),
    );
    $("all").hidden = data.inputs.reduce((n, i) => n + i.bits, 0) > 16;
    inspect(data);
    compiled = source;
    summary =
      "Checked · " +
      data.instructions +
      " instructions · " +
      data.rows +
      " estimated rows";
    $("status").textContent = summary;
  } catch (e) {
    if (id === revision) {
      $("status").textContent = e.message;
      const n = e.message.match(/at instruction (\d+)/)?.[1];
      if (n && !$("inspector").hidden) {
        $("inspector").open = true;
        const gate = $("gate-" + (Number(n) - 1));
        gate?.click();
        gate?.focus();
      }
    }
  }
}
function select(next) {
  clearTimeout(timer);
  view = next;
  $("inspector").hidden = true;
  $("wasm").hidden = view !== "prove";
  for (const b of document.querySelectorAll("[data-view]")) {
    b.setAttribute("aria-pressed", b.dataset.view === view);
    $(b.dataset.view).hidden = b.dataset.view !== view;
  }
  $("program").hidden = $("evaluate").hidden = view !== "prove";
  $("filename").hidden = view === "prove";
  $("filename").textContent =
    view === "verify" ? "statement.zko" : "payment.zko";
  $("tools").hidden = view === "verify";
  $("open").hidden = view !== "prove";
  $("engine").textContent = view === "invoice" ? "ZIP 321 · testnet" : "Halo 2";
  $("source").value = sources[key()];
  $("source").placeholder =
    view === "verify" ? "Load a proof to inspect its program." : "";
  $("run").textContent = labels[view];
  summary =
    view === "verify"
      ? "Review the public statement before verifying."
      : view === "prove"
        ? "Checking…"
        : "Ready to compile";
  reset();
  if (view === "prove") {
    $("all").hidden = true;
    check();
  }
}
document
  .querySelectorAll("[data-go],[data-view]")
  .forEach((b) => (b.onclick = () => select(b.dataset.go || b.dataset.view)));
$("program").onchange = () => {
  $("fields").replaceChildren();
  select("prove");
};
$("source").oninput = () => {
  sources[key()] = $("source").value;
  $("inspector").hidden = true;
  clearTimeout(timer);
  if (view === "prove") {
    $("all").hidden = true;
    compiled = "";
    summary = "Checking…";
    timer = setTimeout(check, 220);
  }
  reset();
};
$("studio").addEventListener("input", (event) => {
  if (event.target.type === "number" || event.target.id === "recipient") {
    reset();
    if (view === "prove" && compiled !== $("source").value) {
      clearTimeout(timer);
      timer = setTimeout(check, 220);
    }
  }
});
function loadProof(data) {
  if (
    typeof data?.source !== "string" ||
    typeof data.proof !== "string" ||
    !Number.isSafeInteger(data.result)
  )
    throw Error("Invalid proof file.");
  bundle = data;
  sources.verify = data.source;
  $("public").replaceChildren();
  $("result").value = data.result;
  select("verify");
  const id = revision;
  request("check", { source: data.source })
    .then((spec) => {
      if (id !== revision) return;
      if (
        !spec.inputs ||
        Object.keys(data.public || {}).length !==
          spec.inputs.filter((i) => i.public).length
      ) {
        bundle = null;
        throw Error("Public fields do not match this program.");
      }
      $("public").replaceChildren(
        ...spec.inputs
          .filter((i) => i.public)
          .map((i) =>
            field(i.name, true, i.bits, data.public?.[i.name], i.kind, i.limit),
          ),
      );
    })
    .catch((e) => {
      if (id === revision) reset(e.message);
    });
}
$("file").onchange = async () => {
  const file = $("file").files[0];
  if (!file) return;
  bundle = null;
  sources.verify = "";
  $("public").replaceChildren();
  $("result").value = "";
  select("verify");
  const id = revision;
  try {
    if (file.size > 32768) throw Error();
    const data = JSON.parse(await file.text());
    if (id === revision) loadProof(data);
  } catch {
    if (id === revision) reset("Choose a zkOrchid proof JSON file.");
  }
};
$("open").onclick = () => $("upload").click();
$("upload").onchange = async () => {
  const file = $("upload").files[0];
  if (!file) return;
  $("upload").value = "";
  if (file.size > 8192)
    return reset("Open a source file of at most 8192 bytes.");
  const source = await file.text();
  if (!sources.user && !$("program").querySelector('[value="user"]'))
    $("program").add(new Option("opened.zko", "user"));
  sources.user = source;
  $("program").value = "user";
  $("program").onchange();
};
function link(label, href) {
  const a = document.createElement("a");
  a.textContent = label;
  a.href = href;
  $("links").append(a);
  return a;
}
function download(content, filename, type) {
  const a = document.createElement("a");
  const href = URL.createObjectURL(new Blob([content], { type }));
  a.href = href;
  a.download = filename;
  a.click();
  setTimeout(() => URL.revokeObjectURL(href), 1000);
}
$("save").onclick = () =>
  download($("source").value, key() + ".zko", "text/plain");
$("wasm").onclick = () => execute("wasm");
$("format").onclick = () => execute("fmt");
$("all").onclick = () => execute("check-all");
$("build").onclick = () => execute("build");
$("evaluate").onclick = () => execute("run");
$("run").onclick = () => execute(view);
async function execute(action) {
  clearTimeout(timer);
  if (["run", "prove"].includes(action) && compiled !== $("source").value) {
    await check();
    if (!compiled || compiled !== $("source").value) return;
  }
  reset("Working…");
  const id = revision;
  $("run").disabled = $("evaluate").disabled = true;
  try {
    const payload = { source: $("source").value };
    if (action === "prove" || action === "run")
      payload.inputs = values("fields");
    if (action === "invoice") payload.recipient = $("recipient").value;
    if (action === "verify") {
      if (!bundle) throw Error("Load a proof file first.");
      Object.assign(payload, {
        proof: bundle.proof,
        version: bundle.version,
        public: values("public"),
        result: $("result").valueAsNumber,
      });
    }
    const data = await request(action, payload);
    if (id !== revision) return;
    if (action === "wasm") {
      download(
        Uint8Array.from(atob(data.wasm), (c) => c.charCodeAt(0)),
        key() + ".wasm",
        "application/wasm",
      );
      $("status").textContent = "Exported · standalone Wasm evaluator";
    } else if (action === "fmt") {
      sources[key()] = $("source").value = data.source.trimEnd();
      reset("Formatted");
      if (view === "prove") await check();
    } else if (action === "check-all") {
      $("status").textContent =
        "All " +
        data.cases.toLocaleString("en-US") +
        " input combinations passed evaluation.";
    } else if (action === "build") {
      download(JSON.stringify(data), key() + ".zkoc", "application/json");
      $("status").textContent = "Compiled · " + data.format;
    } else if (action === "run") {
      $("status").textContent =
        "Public result " + data.result + " · Evaluated without a proof";
    } else if (action === "prove") {
      $("status").textContent =
        "Proof generated · Public result " +
        data.result +
        " · " +
        atob(data.proof).length +
        " bytes";
      url = URL.createObjectURL(
        new Blob([JSON.stringify(data)], { type: "application/json" }),
      );
      link("Download proof", url).download = "zkorchid-proof.json";
      const verify = document.createElement("button");
      verify.textContent = "Inspect & verify →";
      verify.onclick = () => {
        $("file").value = "";
        loadProof(data);
      };
      $("links").append(verify);
    } else if (action === "verify") {
      $("status").textContent = data.valid
        ? "Proof verified · Public result " + payload.result
        : "Verification failed. Check the program, result and proof.";
    } else {
      $("status").textContent = data.uri;
      link("Open in wallet ↗", data.uri);
      const invoice = document.implementation.createHTMLDocument(
        "zkOrchid · Testnet invoice",
      );
      const meta = invoice.createElement("meta");
      meta.name = "viewport";
      meta.content = "width=device-width, initial-scale=1";
      invoice.head.append(meta);
      invoice.body.style.cssText =
        "margin:10vh auto;padding:24px;max-width:620px;background:#f7f7f7;color:#272529;font:18px/1.6 system-ui;overflow-wrap:anywhere";
      const payment = invoice.createElement("a");
      payment.href = data.uri;
      payment.textContent = "Open in a Zcash testnet wallet ↗";
      payment.style.color = "#9e1267";
      const heading = invoice.createElement("h1");
      heading.textContent =
        new URL(data.uri).searchParams.get("amount") + " ZEC";
      invoice.body.append(
        "zkOrchid / Shielded testnet invoice",
        heading,
        payment,
        invoice.createElement("hr"),
        data.uri,
      );
      url = URL.createObjectURL(
        new Blob(["<!doctype html>", invoice.documentElement.outerHTML], {
          type: "text/html",
        }),
      );
      link("Download invoice", url).download = "zkorchid-invoice.html";
    }
  } catch (e) {
    if (id === revision) {
      $("status").textContent = e.message;
      const n = e.message.match(/at instruction (\d+)/)?.[1];
      if (n && !$("inspector").hidden) {
        $("inspector").open = true;
        const gate = $("gate-" + (Number(n) - 1));
        gate?.click();
        gate?.focus();
      }
    }
  } finally {
    if (id === revision) $("run").disabled = $("evaluate").disabled = false;
  }
}
function showThreshold(source) {
  const control = $("limit-control");
  if (!control) return;
  const example = control.closest("figure");
  const { price, count, minimum } = initial.threshold;
  $("unit-price").textContent = price;
  $("quantity").textContent = count;
  control.min = minimum - 40;
  control.max = minimum + 40;
  control.value = minimum;
  async function evaluate() {
    const minimum = control.valueAsNumber;
    $("limit-value").textContent = minimum;
    $("answer").textContent = "…";
    try {
      const { result } = await request("run", { source, inputs: { price, count, minimum } });
      if (control.valueAsNumber !== minimum) return;
      $("answer").textContent = result ? "1 · Minimum met" : "0 · Below minimum";
      example.hidden = false;
    } catch {
      $("answer").textContent = "Evaluation unavailable";
    }
  }
  control.oninput = evaluate;
  evaluate();
}

Promise.all(
  ["threshold", "clamp", "basket"].map(async (name) => {
    const r = await fetch("/" + name + ".zko");
    if (!r.ok) throw Error();
    sources[name] = (await r.text()).trim();
  }),
)
  .then(() => {
    showThreshold(sources.threshold);
    const pick = new URLSearchParams(location.search).get("program");
    if (["product", "clamp", "limits", "basket"].includes(pick))
      $("program").value = pick;
    if (view === "prove") select(pick === "invoice" ? "invoice" : "prove");
  })
  .catch(() => reset("Unable to load program files."));

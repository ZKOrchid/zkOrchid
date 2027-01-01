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
  split: { "costs[0]": 250000, "costs[1]": 500000, "costs[2]": 250001, people: 4, cap: 300000 },
  product: { x: 17, y: 23 },
  limits: { age: 25, lower: 18, upper: 35 },
};
const labels = {
  prove: "Generate proof →",
  verify: "Verify proof →",
  invoice: "Create payment request →",
};
const key = () => (view === "prove" ? $("program").value : view);
const originals = {};
const savedInputs = new Map();
function addProgram(name, filename, source) {
  sources[name] = source;
  $("my-files").hidden = false;
  $("my-files").append(new Option(filename, name));
  $("program").value = name;
  $("program").onchange();
}
function basename() {
  if (view !== "prove") return view;
  return $("program").selectedOptions[0].text.replace(/\.zko$/i, "") || key();
}
function describeProgram() {
  const option = $("program").selectedOptions[0];
  $("program-detail").textContent = !option.dataset.detail
    ? "Your file · Save .zko to keep a copy before leaving this page."
    : sources[key()] === originals[key()] ? option.dataset.detail
    : "Edited example · Save .zko to keep your changes.";
}
function explainResult(value) {
  if ($("source").value !== originals[key()]) return "";
  const descriptions = {
    threshold: value ? "Minimum met" : "Below minimum",
    basket: value ? "Basket meets minimum" : "Basket below minimum",
    product: "Product of x and y",
    clamp: "Final charge",
    split: "Zatoshis per person after the cap",
    limits: value ? "Inside range" : "Outside range",
  };
  return " · " + descriptions[key()];
}
let view = "prove",
  bundle,
  pendingProof,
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
const lab = $("lab") ? createLab() : null;
const starterNames = Object.keys(initial);
function colorCode() {
  const text = $("source").value;
  const pre = $("highlight");
  if (pre.textContent === text + "\n") return;
  const tokens = /\/\/[^\n]*|\b(?:private|public|const|fn|let|mut|return|assert|assert_eq|assert_neq|reveal|enum|struct|for|in|import|invoice|pay|testnet|mainnet|true|false)\b|\b(?:u8|u16|u32|u52|bool|ZEC|ShieldedAddress)\b|\b\d+(?:\.\d+)?\b|[a-zA-Z_]\w*(?=\()/g;
  const fragment = document.createDocumentFragment();
  let offset = 0;
  for (const {0: word, index} of text.matchAll(tokens)) {
    const token = document.createElement("span");
    token.className = word.startsWith("/") ? "comment" : /^\d/.test(word) ? "number"
      : /^(?:u\d+|bool|ZEC|ShieldedAddress)$/.test(word) ? "type"
      : text[index + word.length] === "(" ? "call" : "keyword";
    token.textContent = word;
    fragment.append(text.slice(offset,index), token);
    offset = index + word.length;
  }
  fragment.append(text.slice(offset) + "\n");
  pre.replaceChildren(fragment);
}
function syncScroll() {
  $("lines").scrollTop = $("highlight").scrollTop = $("source").scrollTop;
  $("highlight").scrollLeft = $("source").scrollLeft;
}
const paymentNetwork = () => $("payment-network").value;
const invoiceAction = () => paymentNetwork() === "mainnet" ? "invoice-mainnet" : "invoice";
$("payment-network").value = "testnet";
$("payment-network").onchange = () => {
  const network = paymentNetwork();
  $("recipient").value = "";
  $("source").value = $("source").value
    .replace(/^(\s*invoice\s+)(testnet|mainnet)\b/, (_, prefix) => prefix + network)
    .replace(/(\bpay\s+recipient\s+)\S*(\s+ZEC;)/, (_, prefix, suffix) => prefix + suffix);
  $("source").oninput();
  $("amount").focus();
};
function invoiceAmount() {
  const network = paymentNetwork();
  const real = network === "mainnet";
  $("payment-network").toggleAttribute("data-mainnet", real);
  $("engine").textContent = "ZIP 321 · " + network;
  $("run").textContent = real ? "Create mainnet request →" : labels.invoice;
  $("address-label").textContent = "Shielded-only " + network + " address";
  $("recipient").placeholder = real ? "u1… or zs…" : "utest1… or ztestsapling1…";
  $("network-help").textContent = real
    ? "This requests real ZEC. Your wallet controls approval. No funds move here."
    : "Review it in a testnet wallet.";
  const match = $("source").value.match(/\bpay\s+recipient\s+(\S*)\s+ZEC;/);
  $("amount").disabled = !match;
  if (document.activeElement !== $("amount")) $("amount").value = match?.[1] || "";
}
$("amount").oninput = () => {
  const amount = $("amount").value;
  if (!/^\d*\.?\d*$/.test(amount)) {
    $("amount").value = $("source").value.match(/\bpay\s+recipient\s+(\S*)\s+ZEC;/)?.[1] || "";
    return;
  }
  $("source").value = $("source").value.replace(/(\bpay\s+recipient\s+)\S*(\s+ZEC;)/, (_, prefix, suffix) => prefix + amount + suffix);
  $("source").oninput();
};

function reset(message = summary) {
  $("answer-line").hidden = true;
  $("elapsed").textContent = "";
  revision++;
  $("run").disabled = $("evaluate").disabled = false;
  $("status").textContent = message;
  $("links").replaceChildren();
  if (url) URL.revokeObjectURL(url);
  $("lines").textContent = $("source")
    .value.split("\n")
    .map((_, i) => i + 1)
    .join("\n");
  colorCode();
  syncScroll();
  if (view === "invoice") {
    invoiceAmount();
    lab?.invoice(revision);
  }
  if (view === "verify") lab?.compare();
}
$("source").onscroll = syncScroll;
function request(action, payload) {
  return new Promise((resolve, reject) => {
    const id = ++nextId;
    tasks.set(id, { resolve, reject });
    worker.postMessage({ action, payload, id });
  });
}
function inspect(data) {
  lab?.profile(data);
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
    row.setAttribute("aria-description", "Highlight every input and operation used by this instruction.");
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
function stepper(input, name) {
  const box = document.createElement("div");
  box.className = "number-box";
  input.replaceWith(box);
  box.append(input);
  const update = () => {
    up.disabled = input.max !== "" && input.valueAsNumber >= Number(input.max);
    down.disabled = input.valueAsNumber <= Number(input.min);
  };
  function arrow(increase) {
    const button = document.createElement("button");
    button.type = "button";
    button.setAttribute("aria-label", (increase ? "Increase " : "Decrease ") + name);
    button.onclick = () => {
      if (increase) input.stepUp();
      else input.stepDown();
      input.dispatchEvent(new Event("input", {bubbles: true}));
    };
    box.append(button);
    return button;
  }
  const up = arrow(true), down = arrow(false);
  input.addEventListener("input", update);
  update();
  return box;
}
stepper($("result"), "public result");
if ($("expected")) stepper($("expected"), "expected result");
function field(name, published, bits, value, kind, limit) {
  const group = document.createElement("div");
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
  input.id = label.htmlFor = (view === "verify" ? "claim-" : "input-") + name;
  label.append(meta);
  group.append(label, stepper(input, name));
  return group;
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
  const start = performance.now();
  const id = revision;
  try {
    const data = await request("check", { source });
    if (view !== "prove" || source !== $("source").value || id !== revision)
      return;
    if (!data.inputs) throw Error("Use the Invoice tab for payment programs.");
    const old = [...$("fields").querySelectorAll("input")];
    $("fields").replaceChildren(
      ...data.inputs.map(({ name, bits, public: published, kind, limit }) => {
        const group = field(name, published, bits, "", kind, limit);
        const input = group.querySelector("input");
        const prev = old.find(i => i.name === name && i.dataset.scope === input.dataset.scope);
        if (prev) input.value = prev.value;
        else if (!old.length) {
          const saved = savedInputs.get(key());
          if (saved) input.value = saved.get(name + " " + input.dataset.scope) ?? "";
          else if (Object.hasOwn(initial[key()] || {}, name)) input.value = initial[key()][name];
        }
        input.dispatchEvent(new Event("input"));
        return group;
      }),
    );
    $("all").hidden = data.inputs.reduce((n, i) => n + i.bits, 0) > 16;
    inspect(data);
    lab?.log("Compile", start, data.instructions + " instructions");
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
      lab?.log("Compile", start, "Error");
      lab?.profile(null);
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
  if (next === "verify" && pendingProof) {
    $("file").value = "";
    return loadProof(pendingProof);
  }
  clearTimeout(timer);
  view = next;
  const params = new URLSearchParams();
  if (view !== "prove") params.set("view", view);
  else if (starterNames.includes(key()) && key() !== "threshold") params.set("program", key());
  const link = "/playground" + (params.size ? "?" + params : "");
  $("expand-lab").href = link;
  if (lab) history.replaceState(null, "", link);
  lab?.selectMode(view);
  $("inspector").hidden = true;
  $("wasm").hidden = view !== "prove";
  for (const b of document.querySelectorAll("[data-view]")) {
    b.setAttribute("aria-pressed", b.dataset.view === view);
    $(b.dataset.view).hidden = b.dataset.view !== view;
  }
  $("chooser").hidden = $("evaluate").hidden = view !== "prove";
  $("file-heading").hidden = view === "prove";
  if (view === "prove") describeProgram();
  $("filename").textContent =
    view === "verify" ? "statement.zko" : "payment.zko";
  $("tools").hidden = view === "verify";
  $("open").hidden = view !== "prove";
  $("engine").textContent = view === "invoice" ? "ZIP 321 · " + paymentNetwork() : "Halo 2";
  $("source").value = sources[key()];
  $("source").placeholder =
    view === "verify" ? "Load a proof to inspect its program." : "";
  $("run").textContent = labels[view];
  $("run").setAttribute("aria-description", {
    prove: "Create a Halo 2 proof on this device, then download or verify it.",
    verify: "Check whether the proof matches this source, the public inputs and the result.",
    invoice: "Create a ZIP 321 request. The wallet handles payment approval.",
  }[view]);
  $("save").setAttribute("aria-description", "Download " + basename() + ".zko as editable source code.");
  $("wasm").setAttribute("aria-description", "Download " + basename() + ".wasm to run the calculation outside the editor.");
  $("build").setAttribute("aria-description", "Compile and download " + basename() + ".zkoc for the zkOrchid CLI. The file includes the source.");
  summary =
    view === "verify"
      ? "Review the public statement before verifying."
      : view === "prove"
        ? "Checking…"
        : "Ready to compile";
  reset();
  if (view === "prove") {
    compiled = "";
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
  if (view === "prove") {
    describeProgram();
    lab?.profile(null);
    lab?.drawTests();
  }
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
    if ($("fields").contains(event.target))
      savedInputs.set(key(), new Map([...$("fields").querySelectorAll("input")].map(i => [i.name + " " + i.dataset.scope, i.value])));
    reset();
    if (view === "prove" && compiled !== $("source").value) {
      clearTimeout(timer);
      timer = setTimeout(check, 220);
    }
  }
});
function loadProof(data) {
  if (
    typeof data?.source !== "string" || data.source.length > 8192 ||
    typeof data.proof !== "string" || !data.proof || !atob(data.proof).length ||
    ![2, 3, 4].includes(data.version) || !data.public || typeof data.public !== "object" ||
    Array.isArray(data.public) || !Number.isSafeInteger(data.result) || data.result < 0 ||
    Object.keys(data).some(k => !["source", "proof", "result", "version", "public"].includes(k))
  )
    throw Error("Invalid proof file.");
  pendingProof = null;
  bundle = null;
  sources.verify = data.source;
  $("public").replaceChildren();
  $("result").value = data.result;
  $("result").dispatchEvent(new Event("input"));
  select("verify");
  $("run").disabled = true;
  $("status").textContent = "Checking proof file…";
  const id = revision;
  request("check", { source: data.source })
    .then((spec) => {
      if (id !== revision) return;
      if (
        !spec.inputs ||
        spec.inputs.some(i => i.public && (!Object.hasOwn(data.public, i.name) ||
          !Number.isSafeInteger(data.public[i.name]) || data.public[i.name] < 0 ||
          data.public[i.name] > (i.limit ?? 2 ** i.bits - 1))) ||
        Object.keys(data.public).length !==
          spec.inputs.filter((i) => i.public).length
      ) {
        throw Error("Public fields do not match this program.");
      }
      bundle = data;
      $("run").disabled = false;
      $("status").textContent = summary;
      lab?.remember(data);
      $("public").replaceChildren(
        ...spec.inputs
          .filter((i) => i.public)
          .map((i) =>
            field(i.name, true, i.bits, data.public?.[i.name], i.kind, i.limit),
          ),
      );
    })
    .catch((e) => {
      if (id === revision) {
        bundle = null;
        reset(e.message);
      }
    });
}
$("file").onchange = async () => {
  const file = $("file").files[0];
  if (!file) return;
  bundle = null;
  sources.verify = "";
  $("public").replaceChildren();
  $("result").value = "";
  $("result").dispatchEvent(new Event("input"));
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
  try {
    addProgram("file-" + $("program").length, file.name, await file.text());
  } catch {
    reset("Could not read that source file. Try another .zko file.");
  }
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
  download($("source").value, basename() + ".zko", "text/plain");
$("wasm").onclick = () => execute("wasm");
$("format").onclick = () => execute("fmt");
$("all").onclick = () => execute("check-all");
$("build").onclick = () => execute("build");
$("evaluate").onclick = () => execute("run");
$("run").onclick = () => execute(view);
async function execute(action) {
  clearTimeout(timer);
  if (view === "prove" && compiled !== $("source").value) {
    const before = revision;
    await check();
    if (revision !== before) return;
    if (!compiled || compiled !== $("source").value) return;
  }
  const start = performance.now();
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
    const strict = action === "verify" && lab?.policyRequest(payload);
    const data = strict ? await request("verify-policy", strict) : await request(action === "invoice" ? invoiceAction() : action, payload);
    if (id !== revision) return;
    lab?.result(action, data);
    if (action === "run" || action === "prove") {
      $("answer-line").textContent = "Public result " + data.result + explainResult(data.result);
      $("answer-line").hidden = false;
    }
    lab?.log(strict ? "Policy" : action, start, data.valid === false || data.accepted === false ? "Rejected" : "Completed");
    $("elapsed").textContent = (performance.now() - start).toFixed(1) + " ms";
    if (action === "wasm") {
      download(
        Uint8Array.from(atob(data.wasm), (c) => c.charCodeAt(0)),
        basename() + ".wasm",
        "application/wasm",
      );
      $("status").textContent = "Exported · standalone Wasm evaluator";
    } else if (action === "fmt") {
      sources[key()] = $("source").value = data.source.trimEnd();
      reset("Formatted");
      if (view === "prove") {
        describeProgram();
        lab?.drawTests();
        await check();
      }
    } else if (action === "check-all") {
      $("status").textContent =
        "All " +
        data.cases.toLocaleString("en-US") +
        " input combinations passed evaluation.";
    } else if (action === "build") {
      download(JSON.stringify(data), basename() + ".zkoc", "application/json");
      $("status").textContent = "Compiled · " + data.format;
    } else if (action === "run") {
      $("status").textContent =
        "Public result " + data.result + " · Evaluated without a proof";
    } else if (action === "prove") {
      pendingProof = data;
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
      verify.setAttribute("aria-description", "Review the public values and check this proof on your device.");
      verify.onclick = () => {
        $("file").value = "";
        loadProof(data);
      };
      $("links").append(verify);
    } else if (strict) {
      $("status").textContent = data.accepted
        ? "Policy matched · Program, public inputs and result " + payload.result + " verified."
        : "Policy rejected · Check proof, version, source, public inputs and expected result.";
    } else if (action === "verify") {
      $("status").textContent = data.valid
        ? "Proof verified · Public result " + payload.result + " · No application policy checked."
        : "Verification failed. Check the program, result and proof.";
    } else {
      $("status").textContent = data.uri;
      const network = paymentNetwork();
      link("Open in " + network + " wallet ↗", data.uri);
      const invoice = document.implementation.createHTMLDocument(
        "zkOrchid · " + network + " invoice",
      );
      const meta = invoice.createElement("meta");
      meta.name = "viewport";
      meta.content = "width=device-width, initial-scale=1";
      invoice.head.append(meta);
      invoice.body.style.cssText =
        "margin:10vh auto;padding:24px;max-width:620px;background:#f7f7f7;color:#272529;font:18px/1.6 system-ui;overflow-wrap:anywhere";
      const payment = invoice.createElement("a");
      payment.href = data.uri;
      payment.textContent = "Open in a Zcash " + network + " wallet ↗";
      payment.style.color = "#9e1267";
      const heading = invoice.createElement("h1");
      heading.textContent =
        new URL(data.uri).searchParams.get("amount") + " ZEC";
      invoice.body.append(
        "zkOrchid / Shielded " + network + " invoice",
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
      link("Download invoice", url).download = "zkorchid-" + network + "-invoice.html";
    }
  } catch (e) {
    if (id === revision) {
      lab?.log(action, start, "Error");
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
  ["threshold", "clamp", "basket", "split"].map(async (name) => {
    const r = await fetch("/" + name + ".zko");
    if (!r.ok) throw Error();
    sources[name] = (await r.text()).trim();
  }),
)
  .then(() => {
    Object.assign(originals, sources);
    showThreshold(sources.threshold);
    lab?.examples();
    const params = new URLSearchParams(location.search);
    const pick = params.get("program");
    if (starterNames.includes(pick))
      $("program").value = pick;
    const mode = params.get("view");
    if (view === "prove")
      select(pick === "invoice" || mode === "invoice" ? "invoice" : mode === "verify" ? "verify" : "prove");
  })
  .catch(() => reset("Unable to load program files."));

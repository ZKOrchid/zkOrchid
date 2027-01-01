// The full playground shares the homepage editor and its local Wasm worker.
function createLab() {
  const paneButtons = document.querySelectorAll("[data-pane]");
  let report, proof, currentUri, trusted, generation = 0;
  const suites = new Map();

  function showPane(name) {
    for (const button of paneButtons) {
      button.setAttribute("aria-pressed", button.dataset.pane === name);
      $(button.dataset.pane).hidden = button.dataset.pane !== name;
    }
  }
  for (const button of paneButtons)
    button.onclick = () => showPane(button.dataset.pane);
  $("new-program").onclick = () => {
    let n = 1;
    while (Object.hasOwn(sources, "untitled-" + n)) n++;
    const name = "untitled-" + n;
    addProgram(name, name + ".zko", "");
    $("source").focus();
  };
  $("trace-open").onclick = () => {
    $("inspector").open = true;
    $("inspector").querySelector("summary").focus();
    $("inspector").scrollIntoView({ block: "nearest" });
  };

  function log(action, start, outcome) {
    const duration = (performance.now() - start).toFixed(1) + " ms";
    const row = document.createElement("li");
    for (const text of [new Date().toLocaleTimeString(), action, outcome, duration]) {
      const cell = document.createElement("span");
      cell.textContent = text;
      row.append(cell);
    }
    $("events").prepend(row);
    if ($("events").children.length > 30) $("events").lastChild.remove();
  }
  $("clear-log").onclick = () => $("events").replaceChildren();

  function stats(id, entries) {
    const list = $(id);
    list.replaceChildren();
    for (const [label, value] of entries) {
      const row = document.createElement("div");
      const number = document.createElement("strong");
      number.textContent = value;
      row.append(label, number);
      list.append(row);
    }
  }
  function profile(data) {
    report = data;
    $("profile-stats").replaceChildren();
    $("cost-chart").replaceChildren();
    $("domain-size").textContent = "";
    $("trace-open").hidden = !data;
    $("insight").textContent = "";
    if (!data) return;
    const pub = data.inputs.filter(i => i.public).length;
    $("domain-size").textContent = "k = " + Math.log2(data.domain);
    stats("profile-stats", [
      ["Private / public", (data.inputs.length - pub) + " / " + pub],
      ["Instructions", data.instructions],
      ["Estimated rows", data.rows],
      ["Domain rows", data.domain],
      ["Rows saved", data.saved],
    ]);
    const costs = new Map();
    for (const node of data.graph) {
      const op = Object.keys(node.op)[0];
      costs.set(op, (costs.get(op) || 0) + node.rows);
    }
    for (const [op, rows] of [...costs].sort((a, b) => b[1] - a[1])) {
      const line = document.createElement("div");
      const bar = document.createElement("progress");
      bar.setAttribute("aria-label", op + " estimated rows");
      bar.max = Math.max(data.rows, 1);
      bar.value = rows;
      line.append(op, bar, String(rows));
      $("cost-chart").append(line);
    }
    $("insight").textContent = data.warnings.join(" ");
  }
  function selectMode(next) {
    for (const [id, mode] of [["circuit-profile","prove"],["proof-profile","verify"],["invoice-profile","invoice"]])
      $(id).hidden = mode !== next;
    for (const button of paneButtons)
      button.hidden = (button.dataset.pane === "cases" && next !== "prove") ||
        (button.dataset.pane === "statement" && next === "invoice");
    $("new-program").hidden = next !== "prove";
    if (next !== "invoice") currentUri = "";
    showPane({prove:"cases", verify:"statement", invoice:"journal"}[next]);
    profile(null);
    if (next === "verify") compare();
    drawTests();
  }

  // Bundles and test vectors are kept in memory only.
  function compare() {
    const match = $("source-match");
    if (view === "verify")
      $("run").textContent = $("policy").value.trim() ? "Check policy →" : labels.verify;
    if (!bundle) {
      $("proof-stats").textContent = "Open a proof JSON file or generate one in Prove.";
      match.textContent = "";
      $("restore-proof").hidden = true;
      return;
    }
    $("restore-proof").hidden = false;
    const source = $("source").value.trim();
    const equal = source === bundle.source.trim();
    match.textContent = trusted === undefined
      ? (equal ? "Select a .zko file you trust to compare its source." : "Editor differs from the loaded proof.")
      : (source === trusted ? "Editor matches expected source." : "Expected source differs from the editor.");
    stats("proof-stats", [
      ["Proof version", bundle.version],
      ["Proof bytes", atob(bundle.proof).length],
      ["Public inputs", Object.keys(bundle.public).length],
      ["Claimed result", bundle.result],
      ["Editor source", equal ? "Original" : "Changed"],
    ]);
  }
  $("policy").oninput = () => reset();
  $("clear-trusted").onclick = () => {
    trusted = undefined;
    $("trusted-file").value = "";
    $("clear-trusted").hidden = true;
    reset();
  };
  $("trusted-file").onchange = async () => {
    const file = $("trusted-file").files[0];
    trusted = undefined;
    $("clear-trusted").hidden = !file;
    reset();
    if (!file) return;
    try {
      if (file.size > 8192) throw Error();
      const text = await file.text();
      if ($("trusted-file").files[0] !== file) return;
      trusted = text.trim();
      compare();
    } catch {
      if ($("trusted-file").files[0] !== file) return;
      trusted = null;
      $("source-match").textContent = "Choose a readable .zko file under 8 KiB.";
    }
  };
  $("restore-proof").onclick = () => loadProof(bundle);
  function remember(data) {
    proof = data;
    $("empty-proof").hidden = !!proof;
    $("proof-content").hidden = !proof;
    $("proof-hash").textContent = "";
    if (proof) request("proofHash", proof.proof).then(({ hash }) => {
      if (proof === data) $("proof-hash").textContent = "SHA-256 of proof bytes · " + hash;
    }).catch(() => {
      if (proof === data) $("proof-hash").textContent = "Digest unavailable";
    });
    $("proof-json").textContent = "";
    if (proof) {
      const {proof: bytes, ...statement} = proof;
      $("proof-json").textContent = JSON.stringify({...statement, proof: bytes}, null, 2);
    }
    $("proof-info").textContent = proof
      ? "Halo 2 · v" + proof.version + " · " + atob(proof.proof).length + " proof bytes"
      : "";
    compare();
  }
  $("load-paste").onclick = () => {
    $("paste-status").textContent = "";
    try {
      const text = $("pasted").value;
      if (new TextEncoder().encode(text).length > 32768) throw Error();
      loadProof(JSON.parse(text));
      $("file").value = $("pasted").value = "";
      $("paste").open = false;
      $("studio").scrollIntoView();
    } catch {
      $("paste-status").textContent = "Choose a valid zkOrchid JSON proof up to 32 KiB.";
      if (view === "verify") reset("Paste failed. The current statement is unchanged.");
    }
  };
  $("proof-save").onclick = () => download(JSON.stringify(proof), "zkorchid-proof.json", "application/json");
  $("proof-use").onclick = () => {
    $("file").value = "";
    loadProof(proof);
    $("studio").scrollIntoView();
  };
  $("proof-clear").onclick = () => {
    remember(null);
    pendingProof = bundle = null;
    $("file").value = $("trusted-file").value = $("policy").value = "";
    $("clear-trusted").hidden = true;
    trusted = undefined;
    sources.verify = "";
    $("public").replaceChildren();
    $("result").value = "";
    $("result").dispatchEvent(new Event("input"));
    if (view === "verify") select("verify");
    else reset();
  };

  async function invoice(id) {
    currentUri = "";
    $("invoice-qr").hidden = $("save-qr").hidden = $("copy-uri").hidden = true;
    const source = $("source").value;
    const recipient = $("recipient").value.trim();
    const entries = [["Network", "Zcash " + paymentNetwork()], ["Request", "ZIP 321"]];
    stats("invoice-stats", entries);
    $("address-check").textContent = "";
    try {
      const spec = await request("check", { source });
      if (revision !== id) return;
      if (!Number.isSafeInteger(spec.zatoshis)) throw Error("Use an invoice program.");
      if (spec.source.split(/\s+/)[1] !== paymentNetwork()) throw Error("Choose the same network in the source and network menu.");
      entries.push(["Zatoshis", spec.zatoshis.toLocaleString("en-US")]);
      stats("invoice-stats", entries);
      if (!recipient) {
        $("address-check").textContent = "Enter a recipient to check its shielded receivers.";
        return;
      }
      await request(invoiceAction(), {source, recipient});
      if (revision !== id) return;
      $("address-check").textContent = "Valid shielded-only " + paymentNetwork() + " address.";
    } catch (e) {
      if (revision === id) $("address-check").textContent = e.message;
    }
  }
  async function renderQr(uri) {
    const canvas = $("invoice-qr");
    try {
      const { qrcode } = await import("/qrcode.js");
      if (uri !== currentUri || view !== "invoice") return;
      const code = qrcode(0, "M");
      code.addData(uri, "Byte");
      code.make();
      const n = code.getModuleCount();
      const scale = 8;
      canvas.width = canvas.height = (n + 8) * scale;
      const ctx = canvas.getContext("2d");
      ctx.fillStyle = "white";
      ctx.fillRect(0, 0, canvas.width, canvas.height);
      ctx.fillStyle = "#241e35";
      for (let row = 0; row < n; row++)
        for (let col = 0; col < n; col++)
          if (code.isDark(row, col))
            ctx.fillRect((col + 4) * scale, (row + 4) * scale, scale, scale);
      canvas.hidden = $("save-qr").hidden = false;
    } catch {
      $("address-check").textContent = "QR unavailable. Use the ZIP 321 link below.";
    }
  }
  $("save-qr").onclick = () => {
    const uri = currentUri;
    $("invoice-qr").toBlob(blob => {
      if (uri !== currentUri) return;
      if (blob) download(blob, "zkorchid-" + paymentNetwork() + "-invoice.png", "image/png");
      else $("address-check").textContent = "Could not save QR image.";
    });
  };
  $("copy-uri").onclick = async () => {
    const value = currentUri;
    try {
      await navigator.clipboard.writeText(value);
      if (value === currentUri) $("copy-uri").textContent = "Copied";
    } catch {
      if (value !== currentUri) return;
      const selection = window.getSelection();
      selection.selectAllChildren($("status"));
      $("copy-uri").textContent = "URI selected · copy manually";
    }
  };
  function result(action, data) {
    if (action === "prove") {
      remember(data);
      showPane("statement");
    }
    if (action === "invoice") {
      currentUri = data.uri;
      renderQr(currentUri);
      $("copy-uri").textContent = "Copy ZIP 321 URI";
      $("copy-uri").hidden = false;
    }
  }

  function drawTests(results = []) {
    generation++;
    $("test-rows").replaceChildren();
    $("test-status").textContent = "";
    const suite = suites.get(key()) || [];
    $("test-run").disabled = $("save-cases").disabled = $("clear-cases").disabled = !suite.length;
    suite.forEach((test, index) => {
      const row = $("test-rows").insertRow();
      const outcome = results[index];
      row.dataset.outcome = outcome?.status || "Ready";
      const inputs = Object.entries(test.inputs).map(([n, v]) => n + "=" + v).join(", ");
      for (const value of [index + 1, inputs || "No inputs", test.result ?? test.should_fail, outcome?.value ?? "—", row.dataset.outcome])
        row.insertCell().textContent = value;
      const remove = document.createElement("button");
      remove.textContent = "×";
      remove.setAttribute("aria-label", "Remove case " + (index + 1));
      remove.onclick = () => {
        suite.splice(index, 1);
        drawTests();
      };
      row.insertCell().append(remove);
    });
    if (results.length)
      $("test-status").textContent = results.filter(r => r.status === "Pass").length + " of " + results.length + " passed";
    else if (!suite.length)
      $("test-status").textContent = "Add inputs with an expected result or import a test file.";
  }
  const number = value => Number.isSafeInteger(value) && value >= 0;
  function validCase(test) {
    return test && Object.keys(test).length === 2 &&
      (number(test.result) || ["assertion", "underflow", "division_by_zero"].includes(test.should_fail)) &&
      test.inputs && typeof test.inputs === "object" &&
      !Array.isArray(test.inputs) && Object.values(test.inputs).every(number);
  }
  function validateInputs(inputs) {
    if (!report || compiled !== $("source").value) throw Error("Check the program first.");
    if (Object.keys(inputs).length !== report.inputs.length ||
        !report.inputs.every(i => Object.hasOwn(inputs, i.name)))
      throw Error("Input names must match the current program.");
  }
  async function examples() {
    for (const name of ["threshold", "basket", "split"]) {
      try {
        const response = await fetch("/" + name + ".json");
        if (!response.ok) continue;
        const tests = await response.json();
        if (!suites.has(name) && Array.isArray(tests) && tests.every(validCase)) {
          suites.set(name, tests);
          if (key() === name) drawTests();
        }
      } catch { /* Custom tests remain available offline. */ }
    }
  }
  $("clear-cases").onclick = () => {
    suites.set(key(), []);
    drawTests();
  };
  $("save-cases").onclick = () => download(JSON.stringify(suites.get(key()), null, 2), basename() + ".json", "application/json");
  $("import-cases").onclick = () => $("cases-file").click();
  $("cases-file").onchange = async () => {
    const file = $("cases-file").files[0];
    if (!file) return;
    $("cases-file").value = "";
    const name = key();
    try {
      if (file.size > 65536) throw Error("Test files are limited to 64 KiB.");
      const tests = JSON.parse(await file.text());
      if (name !== key()) return;
      if (!Array.isArray(tests) || !tests.length || !tests.every(validCase))
        throw Error("Each case needs numeric inputs and either result or should_fail.");
      tests.forEach(test => validateInputs(test.inputs));
      const merged = [...(suites.get(name) || []), ...tests];
      if (merged.length > 64) throw Error("Keep at most 64 cases per file.");
      suites.set(name, merged);
      drawTests();
    } catch (e) {
      $("test-status").textContent = e instanceof SyntaxError ? "Invalid JSON." : e.message;
    }
  };
  $("expectation").onchange = () => {
    $("expected").parentElement.hidden = $("expectation").value !== "result";
  };
  $("add-case").onclick = () => {
    const expected = $("expectation").value;
    const test = { inputs: values("fields") };
    if (expected === "result") test.result = $("expected").valueAsNumber;
    else test.should_fail = expected;
    try {
      validateInputs(test.inputs);
      if (!validCase(test)) throw Error("Enter whole, non-negative inputs and an expected result.");
      const suite = suites.get(key()) || [];
      if (suite.length >= 64) throw Error("Keep at most 64 cases per file.");
      suite.push(test);
      suites.set(key(), suite);
      $("expected").value = "";
      $("expected").dispatchEvent(new Event("input"));
      drawTests();
    } catch (e) {
      $("test-status").textContent = e.message;
    }
  };
  $("test-run").onclick = async () => {
    drawTests();
    const id = generation;
    const source = $("source").value;
    const rows = [];
    const start = performance.now();
    $("test-run").disabled = true;
    $("test-status").textContent = "Running tests…";
    for (const test of suites.get(key())) {
      try {
        validateInputs(test.inputs);
        const {actual, passed} = await request("test-case", {source, case: test});
        rows.push({value: actual, status: passed ? "Pass" : "Fail"});
      } catch (e) { rows.push({value: e.message, status: "Error"}); }
      if (id !== generation) return;
    }
    drawTests(rows);
    log("Tests", start, $("test-status").textContent);
  };
  function policyRequest(statement) {
    if (trusted === null) throw Error("Replace or remove the unreadable expected source.");
    if ($("trusted-file").files.length && trusted === undefined)
      throw Error("Wait for the expected source to load.");
    if (trusted !== undefined && trusted !== $("source").value.trim())
      throw Error("Verification blocked. The editor differs from the expected source.");
    const text = $("policy").value.trim();
    if (!text) return null;
    if (!trusted) throw Error("Choose your trusted .zko file to check a policy.");
    if (statement.source !== bundle.source || statement.result !== bundle.result ||
        Object.keys(bundle.public).some(k => statement.public[k] !== bundle.public[k]))
      throw Error("Restore the original statement before checking a policy.");
    try {
      return {bundle, source: trusted, policy: JSON.parse(text)};
    } catch {
      throw Error("Expected statement must be JSON with public and result fields.");
    }
  }
  return {policyRequest, selectMode, profile, result, invoice, compare, remember, drawTests, examples, log};
}

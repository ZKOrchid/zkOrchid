import init, { sha256 } from "/runtime/zkorchid.js";

const input = document.querySelector("#archive");
const report = document.querySelector("#digest");
const manifest = document.querySelector('a[download][href="/downloads/SHA256SUMS"]');

if (manifest) {
  input.disabled = false;
  input.onchange = async () => {
    const file = input.files[0];
    if (!file) {
      report.textContent = "Choose a zkOrchid release file.";
      return;
    }
    input.disabled = true;
    report.textContent = "Checking locally…";
    try {
      const response = await fetch(manifest.href);
      if (!response.ok) throw Error();
      const entries = (await response.text()).trim().split(/\r?\n/).map(line => line.split(/  /));
      const matches = entries.filter(([, name]) => name === file.name);
      if (matches.length !== 1 || !/^[0-9a-f]{64}$/.test(matches[0][0])) {
        report.textContent = "Unknown release name. Use the original filename from Downloads.";
        return;
      }
      if (file.size > 32 * 1024 * 1024) {
        report.textContent = "File exceeds 32 MiB. Check it with the commands below.";
        return;
      }
      await init();
      const actual = sha256(new Uint8Array(await file.arrayBuffer()));
      report.textContent = actual === matches[0][0]
        ? "SHA-256 matches " + file.name + "."
        : "Checksum mismatch. Do not install this file.";
      report.textContent += "\n" + actual;
    } catch {
      report.textContent = "Could not check the file. Use the commands below.";
    } finally {
      input.disabled = false;
    }
  };
} else {
  report.textContent = "No release manifest on this host.";
}

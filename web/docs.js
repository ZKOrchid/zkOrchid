const chapters = [...document.querySelectorAll(".contents a[href^='#']")];
const sections = chapters.map((link) => {
  const heading = document.querySelector(link.hash);
  let node = heading,
    text = "";
  do {
    text += " " + node.textContent;
    node = node.nextElementSibling;
  } while (node && node.tagName !== "H2");
  return { link, heading, text: text.toLowerCase() };
});
function markChapter() {
  const current =
    sections
      .filter((s) => s.heading.getBoundingClientRect().top < 150)
      .at(-1) || sections[0];
  sections.forEach(({ link }) =>
    link.setAttribute(
      "aria-current",
      link === current.link ? "location" : "false",
    ),
  );
}
window.addEventListener("scroll", markChapter, { passive: true });
markChapter();
const search = document.querySelector("#find");
search.oninput = () => {
  const words = search.value.trim().toLowerCase().split(/\s+/);
  sections.forEach(
    ({ link, text }) => (link.hidden = !words.every((w) => text.includes(w))),
  );
  document.querySelector("#empty").hidden = chapters.some((a) => !a.hidden);
};
search.onkeydown = (event) => {
  if (event.key === "Enter") chapters.find((a) => !a.hidden)?.click();
  if (event.key === "Escape") {
    search.value = "";
    search.oninput();
  }
};
for (const pre of document.querySelectorAll(".reference pre")) {
  const bar = document.createElement("div");
  bar.className = "codebar";
  const copy = document.createElement("button");
  copy.textContent = "Copy";
  copy.setAttribute("aria-description", "Copy this code block to your clipboard.");
  copy.onclick = async () => {
    try {
      if (navigator.clipboard)
        await navigator.clipboard.writeText(pre.textContent.trim());
      else {
        const range = document.createRange();
        range.selectNodeContents(pre);
        const selection = window.getSelection();
        selection.removeAllRanges();
        selection.addRange(range);
        if (!document.execCommand("copy")) throw Error();
        selection.removeAllRanges();
      }
      copy.textContent = "Copied";
    } catch {
      copy.textContent = "Select and copy";
    }
    setTimeout(() => (copy.textContent = "Copy"), 1800);
  };
  bar.append(
    "zkOrchid / " +
      pre
        .closest("article")
        .querySelector(".eyebrow")
        .textContent.trim()
        .split("/")
        .at(-1)
        .trim(),
    copy,
  );
  pre.before(bar);
}

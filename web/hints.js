// The description remains available to assistive technology without the visual hint.
(() => {
  const tip = document.createElement("div");
  tip.id = "hint";
  tip.hidden = true;
  tip.setAttribute("aria-hidden", "true");
  document.body.append(tip);
  let active, timer;
  function hide() {
    clearTimeout(timer);
    active = null;
    tip.hidden = true;
  }
  function show(element, delay) {
    if (element === active) return;
    hide();
    if (!element) return;
    active = element;
    timer = setTimeout(() => {
      const rect = element.getBoundingClientRect();
      if (!rect.width) return hide();
      tip.textContent = element.getAttribute("aria-description");
      tip.hidden = false;
      const left = rect.left + (rect.width - tip.offsetWidth) / 2;
      const above = rect.top - tip.offsetHeight - 9;
      tip.style.left = Math.max(8, Math.min(innerWidth - tip.offsetWidth - 12, left)) + "px";
      tip.style.top = (above > 8 ? above : rect.bottom + 9) + "px";
    }, delay);
  }
  document.addEventListener("pointerover", e => {
    if (e.pointerType === "mouse") show(e.target.closest("[aria-description]"), 300);
  });
  document.addEventListener("pointerout", e => {
    if (active && !active.contains(e.relatedTarget)) hide();
  });
  document.addEventListener("focusin", e => {
    if (e.target.matches("[aria-description]:focus-visible")) show(e.target, 0);
  });
  document.addEventListener("focusout", hide);
  document.addEventListener("keydown", e => { if (e.key === "Escape") hide(); });
  document.addEventListener("pointerdown", hide);
  document.addEventListener("click", hide);
  document.addEventListener("scroll", hide, true);
  window.addEventListener("resize", hide);
})();

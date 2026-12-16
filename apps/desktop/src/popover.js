/* The small (i) button that holds a setting's explanation. One popover is
   open at a time. It opens on click (or Enter/Space), after resting the
   pointer on the button for 400 ms, and on gamepad Y while the button has
   focus (`openPopoverFor`); Esc, gamepad B (`closePopover`) and a click
   elsewhere close it. */

let popoverOpen = null; // { button, box, byHover }
let popoverSeq = 0;

function closePopover() {
  if (!popoverOpen) return false;
  popoverOpen.box.remove();
  popoverOpen.button.setAttribute("aria-expanded", "false");
  popoverOpen = null;
  return true;
}

function openPopoverFor(button, byHover = false) {
  if (popoverOpen?.button === button) {
    popoverOpen.byHover = popoverOpen.byHover && byHover;
    return;
  }
  closePopover();
  const box = document.createElement("div");
  box.className = "popover";
  box.id = button.getAttribute("aria-describedby");
  box.setAttribute("role", "tooltip");
  box.textContent = button.dataset.info;
  document.body.append(box);
  const r = button.getBoundingClientRect();
  const w = box.offsetWidth;
  const left = Math.max(10, Math.min(window.innerWidth - w - 10, r.left + r.width / 2 - w / 2));
  const below = r.bottom + 8 + box.offsetHeight < window.innerHeight - 10;
  box.style.left = `${left}px`;
  box.style.top = `${below ? r.bottom + 8 : r.top - box.offsetHeight - 8}px`;
  box.classList.toggle("above", !below);
  button.setAttribute("aria-expanded", "true");
  popoverOpen = { button, box, byHover };
}

function infoButton(text) {
  const b = document.createElement("button");
  b.type = "button";
  b.className = "info-btn";
  b.textContent = "i";
  b.dataset.info = text;
  b.setAttribute("aria-label", "More about this setting");
  b.setAttribute("aria-expanded", "false");
  b.setAttribute("aria-describedby", `popover-${++popoverSeq}`);
  let timer = null;
  b.addEventListener("click", (e) => {
    e.stopPropagation();
    if (popoverOpen?.button === b && !popoverOpen.byHover) closePopover();
    else {
      openPopoverFor(b);
      popoverOpen.byHover = false;
    }
  });
  b.addEventListener("mouseenter", () => {
    timer = setTimeout(() => openPopoverFor(b, true), 400);
  });
  b.addEventListener("mouseleave", () => {
    clearTimeout(timer);
    if (popoverOpen?.button === b && popoverOpen.byHover) closePopover();
  });
  b.addEventListener("blur", () => {
    if (popoverOpen?.button === b) closePopover();
  });
  return b;
}

document.addEventListener("keydown", (e) => {
  if (e.key === "Escape" && closePopover()) e.stopPropagation();
});
document.addEventListener("click", (e) => {
  if (popoverOpen && !popoverOpen.box.contains(e.target)) closePopover();
});
document.addEventListener("scroll", () => closePopover(), true);

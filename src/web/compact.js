"use strict";
// Small windows and touch screens. Where the lists and the throttles do not fit next to each other, their tabs
// are in one row and only one part is shown ("compact"). There and on a touch screen the arrow at the tabs
// hides everything under them, so that the plan gets the whole screen. The page itself never scrolls, Stop
// has to stay in sight. The looks of it are in panel.css.

const lowerPart = $(".bottom"), touchScreen = matchMedia("(pointer:coarse)");
/// By the room that is left beside the guide
function fitLayout() {
  const guide = $("#guide"), beside = guide.hidden || guide.offsetWidth >= innerWidth ? 0 : guide.offsetWidth;
  const compact = innerWidth - beside <= (touchScreen.matches ? 1050 : 860), all = document.documentElement.classList;
  all.toggle("compact", compact);
  all.toggle("folds", compact || touchScreen.matches);
}
function foldLower(folded) {
  document.documentElement.classList.toggle("folded", folded);
  const b = $("#fold"), name = folded ? say("Show the lower part", "Ukázat spodní část", "Unteren Teil zeigen") : say("Hide the lower part", "Skrýt spodní část", "Unteren Teil ausblenden");
  b.title = b.ariaLabel = name; b.setAttribute("aria-expanded", !folded);
  sessionStorage.setItem("folded", folded ? "1" : "0");
}
/// "locos" or "throttles"; without the compact layout both are shown
function showPart(part) {
  lowerPart.dataset.part = part;
  sessionStorage.setItem("part", part);
  foldLower(false);
  if (document.documentElement.classList.contains("compact") && sizes[2]) showNotices(false);
}
/// The guide marks a control that may be in the other part
function reveal(e) {
  const part = e && ["locos", "throttles"].find(p => e.closest(`.bottom .${p}`));
  if (part && !e.closest(".tabs")) showPart(part);
}

for (const part of ["locos", "throttles"]) for (const tab of document.querySelectorAll(`.${part} [role=tab]`)) tab.addEventListener("click", () => {
  showPart(part); tab.scrollIntoView({block:"nearest", inline:"nearest"});
});
$("#fold").onclick = () => {
  const fold = !document.documentElement.classList.contains("folded");
  if (fold && sizes[2]) showNotices(false);
  foldLower(fold);
};
$("#openNotices").addEventListener("click", () => foldLower(false));
lowerPart.dataset.part = sessionStorage.getItem("part") === "throttles" ? "throttles" : "locos";
foldLower(sessionStorage.getItem("folded") === "1");
fitLayout();
addEventListener("resize", fitLayout);
touchScreen.addEventListener("change", fitLayout);

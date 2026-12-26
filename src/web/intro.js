"use strict";
// The logo in the first three seconds of the program: tracks are laid, a route is set, a train
// passes and the logo moves to its place. A key or a click skips it. Only window.rs marks the
// page with the class "intro", so the way back from the panel is without it.
if (document.body.classList.contains("intro")) {
  const LONG = 2350, FLIGHT = 620, page = document.body, real = document.querySelector("header svg");
  const intro = document.createElement("div"), logo = real.cloneNode(true), name = document.createElement("b");
  const end = () => { page.classList.remove("intro"); intro.remove(); removeEventListener("keydown", skip, true); };
  // nothing under it may be pressed before it is seen
  const skip = e => { e.preventDefault(); e.stopPropagation(); end(); };
  intro.id = "intro"; intro.setAttribute("aria-hidden", "true");
  name.textContent = "Hradlo";
  const [main, branch] = logo.querySelectorAll("path"), train = branch.cloneNode();
  train.setAttribute("d", "M190 640H330L500 390H834"); train.setAttribute("stroke", "#fff");
  branch.after(train);
  [main, branch, train].forEach((p, i) => { p.setAttribute("pathLength", 100); p.setAttribute("class", ["main", "branch", "train"][i]); });
  intro.append(logo, name); page.append(intro);
  if (matchMedia("(prefers-reduced-motion: reduce)").matches) end();
  else {
    addEventListener("keydown", skip, true); intro.onpointerdown = skip;
    setTimeout(() => {
      if (!intro.isConnected) return;
      const a = logo.getBoundingClientRect(), b = real.getBoundingClientRect();
      intro.classList.add("leaves");
      const flight = logo.animate([{transform:"none"}, {transform:`translate(${b.left + b.width / 2 - a.left - a.width / 2}px,${b.top + b.height / 2 - a.top - a.height / 2}px) scale(${b.width / a.width})`}],
        {duration:FLIGHT, easing:"cubic-bezier(.6,0,.15,1)", fill:"forwards"});
      flight.onfinish = end;
      setTimeout(end, FLIGHT + 200);
    }, LONG);
  }
}

"use strict";
// The window on macOS and Windows has no title bar of its own: its buttons are in the header of the
// panel, and the top of every page moves the window. macOS draws the buttons itself, on Windows they
// are here. window.rs puts this script into the pages of the window, a browser never gets it.
{
  const SYSTEM = "/*system*/", STYLE = "/*titlebar.css*/";
  const HEIGHT = 46;                                 // of the header of the panel, see panel.css
  const CONTROLS = "button,input,select,textarea,a,label,summary,[tabindex],[role=button],.popup,#guide";
  const root = () => document.documentElement, send = what => window.ipc.postMessage(`bar ${what}`);
  /// Is it a free place at the top? A dialog covers the page, but beside it the window can be moved.
  const isBar = e => {
    if (e.button || e.clientY >= HEIGHT || !(e.target instanceof Element) || e.target.closest(CONTROLS)) return false;
    const dialog = e.target.closest("dialog"), r = dialog && dialog.getBoundingClientRect();
    return !r || e.clientX < r.left || e.clientX > r.right || e.clientY < r.top || e.clientY > r.bottom;
  };
  // the second press comes as the last one of a double click
  addEventListener("mousedown", e => {
    if (e.target.id === "windowEdge" || !isBar(e)) return;
    e.preventDefault();
    send(e.detail === 2 ? "zoom" : "drag");
  });
  window.showTitleBar = (shown, maximized) => {
    root().classList.toggle("titlebar", shown);
    root().classList.toggle("maximized", maximized);
    const zoom = document.querySelector("#windowButtons .zoom");
    if (zoom) drawZoom(zoom, maximized);
  };

  // --- buttons of the window on Windows, in the size and order of the system
  const mark = d => {
    const NS = "http://www.w3.org/2000/svg", e = document.createElementNS(NS, "svg"), path = document.createElementNS(NS, "path");
    e.setAttribute("viewBox", "0 0 10 10"); e.setAttribute("aria-hidden", true);
    path.setAttribute("d", d); e.append(path);
    return e;
  };
  const label = (b, name) => { b.title = name; b.setAttribute("aria-label", name); };
  const drawZoom = (b, maximized) => {
    label(b, maximized ? say("Restore", "Obnovit", "Wiederherstellen") : say("Maximize", "Maximalizovat", "Maximieren"));
    b.replaceChildren(mark(maximized ? "M.5 2.5h7v7h-7zM2.5 2.5v-2h7v7h-2" : "M.5 .5h9v9h-9z"));
  };
  function addButtons() {
    const box = document.createElement("div"), edge = document.createElement("div");
    box.id = "windowButtons"; edge.id = "windowEdge";
    const button = (what, name, d) => {
      const b = document.createElement("button");
      // like those of the system they are not reached by the Tab key
      b.type = "button"; b.className = what; b.tabIndex = -1;
      label(b, name); b.append(mark(d));
      b.onclick = () => send(what);
      box.append(b);
    };
    button("minimize", say("Minimize", "Minimalizovat", "Minimieren"), "M0 5.5h10");
    button("zoom", "", "");
    button("close", say("Close", "Zavřít", "Schließen"), "M.5 .5l9 9M9.5 .5l-9 9");
    drawZoom(box.children[1], false);
    // the other edges belong to the system, this one is covered by the page
    edge.onmousedown = e => { if (!e.button) { e.preventDefault(); send(e.clientX < 10 ? "northwest" : e.clientX > innerWidth - 10 ? "northeast" : "north"); } };
    // an open dialog covers the page, so they have to be inside
    const place = () => { const home = document.querySelector("dialog[open]") || document.body; if (box.parentNode !== home) home.append(box, edge); };
    for (const d of document.querySelectorAll("dialog")) new MutationObserver(place).observe(d, {childList:true, attributes:true, attributeFilter:["open"]});
    place();
  }
  addEventListener("DOMContentLoaded", () => {
    const style = document.createElement("style");
    style.textContent = STYLE;
    document.head.append(style);
    root().classList.add(SYSTEM);
    // the empty page before the first one has no lang.js
    if (SYSTEM === "windows" && typeof say === "function") addButtons();
    showTitleBar(true, false);
    send("state");
  });
}

"use strict";
// What belongs to a web browser and not into the window. The menu of a page has "Print", which freezes the
// panel, so the trains driven from it stop. "Back", also by a side button of the mouse, leaves the panel while
// trains run. Only fields with text keep the menu, for copying and pasting.
// window.rs puts this script into the pages of the window, a browser never gets it.
{
  const TEXT = "textarea,input:is(:not([type]),[type=text],[type=search],[type=number])";
  addEventListener("contextmenu", e => { if (!(e.target instanceof Element) || !e.target.closest(TEXT)) e.preventDefault(); });
  addEventListener("keydown", e => { if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === "p") e.preventDefault(); });
  for (const press of ["mousedown", "mouseup"]) addEventListener(press, e => { if (e.button === 3 || e.button === 4) e.preventDefault(); });
}

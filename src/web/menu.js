"use strict";
// The menu of a web page does not belong into the window: "Print" freezes the panel, so the trains driven
// from it stop, and "Back" leaves it. Only fields with text keep the menu, for copying and pasting.
// window.rs puts this script into the pages of the window, a browser never gets it.
{
  const TEXT = "textarea,input:is(:not([type]),[type=text],[type=search],[type=number])";
  addEventListener("contextmenu", e => { if (!(e.target instanceof Element) || !e.target.closest(TEXT)) e.preventDefault(); });
  addEventListener("keydown", e => { if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === "p") e.preventDefault(); });
}

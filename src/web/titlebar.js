"use strict";
// The window on macOS has no title bar of its own: its buttons are in the header of the panel, and
// the top of every page moves the window. window.rs puts this script into the pages of the
// window, a browser never gets it.
{
  const HEIGHT = 46;                                 // of the header of the panel, see panel.css
  const CONTROLS = "button,input,select,textarea,a,label,summary,[tabindex],[role=button],.popup,#guide";
  /// Is it a free place at the top? A dialog covers the page, but beside it the window can be moved.
  const isBar = e => {
    if (e.button || e.clientY >= HEIGHT || !(e.target instanceof Element) || e.target.closest(CONTROLS)) return false;
    const dialog = e.target.closest("dialog"), r = dialog && dialog.getBoundingClientRect();
    return !r || e.clientX < r.left || e.clientX > r.right || e.clientY < r.top || e.clientY > r.bottom;
  };
  // the second press comes as the last one of a double click
  addEventListener("mousedown", e => {
    if (!isBar(e)) return;
    e.preventDefault();
    window.ipc.postMessage(e.detail === 2 ? "bar zoom" : "bar drag");
  });
  window.showTitleBar = shown => document.documentElement.classList.toggle("titlebar", shown);
  addEventListener("DOMContentLoaded", () => { showTitleBar(true); window.ipc.postMessage("bar state"); });
}

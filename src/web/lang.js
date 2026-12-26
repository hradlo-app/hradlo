"use strict";
// Language of the page. The program says which one in <html lang>, see src/lang.rs. Every
// text has all versions next to each other: say("Track", "Kolej", "Gleis") in the scripts and
// <b data-cs="Kolej" data-de="Gleis">Track</b> or data-cs-title="..." in the pages.
const LANGUAGE = document.documentElement.lang, LOCALE = LANGUAGE === "en" ? "en-GB" : LANGUAGE;
const say = (english, czech, german) => ({cs:czech, de:german})[LANGUAGE] ?? english;
/// A name in the middle of a sentence; German nouns keep their capital letter
const inside = name => LANGUAGE === "de" ? name : name.toLowerCase();
function translatePage() {
  if (LANGUAGE === "en") return;
  const mark = `data-${LANGUAGE}`;
  for (const e of document.querySelectorAll(`[${mark}]`)) e.textContent = e.getAttribute(mark);
  for (const name of ["title", "aria-label"]) for (const e of document.querySelectorAll(`[${mark}-${name}]`)) e.setAttribute(name, e.getAttribute(`${mark}-${name}`));
}
/// The picture is dark on white, otherwise some cameras can not read it
function qrPicture({size, path}) {
  const NS = "http://www.w3.org/2000/svg", svg = document.createElementNS(NS, "svg"), squares = document.createElementNS(NS, "path");
  svg.setAttribute("viewBox", `-4 -4 ${size + 8} ${size + 8}`); svg.setAttribute("role", "img"); svg.setAttribute("class", "qr"); svg.setAttribute("shape-rendering", "crispEdges");
  svg.setAttribute("aria-label", say("QR code with the address and the code", "QR kód s adresou a kódem", "QR-Code mit der Adresse und dem Code"));
  squares.setAttribute("d", path); svg.append(squares);
  return svg;
}

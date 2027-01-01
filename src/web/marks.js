"use strict";
// Notes and closures of tracks and switches: a yellow tag or cross on the plan, in the JOP a colored
// background of the track, in the IECC a closed track has blue edges. They belong to the operation and not to the drawing, and the program keeps them, see src/controller/marks.rs.

const MARK = {closed:"M-7 -7L7 7M7 -7L-7 7", note:"M-7 -5H3L8 0L3 5H-7Z"};
let markLayer = null, bandLayer = null, switchBands = null, markKey = null, markBoxes = [];

/// What is on the section or on the switch with the address: {closed, text}
function markOf(kind, number) {
  const m = state && state.marks.find(m => m[0] === kind && (kind === "section" ? sameSection(m[1], number) : m[1] === number));
  return m ? {closed:m[2], text:m[3]} : null;
}
const markWords = m => m.closed ? say("closed", "výluka", "gesperrt") + (m.text ? `, ${m.text}` : "") : m.text;

/// At the end of the longest free piece of the track, names of trains are in its middle
function markPlace(i) {
  const pieces = namePlaces(plan.sections[i], i), [x, y, room] = pieces.reduce((a, b) => b[2] > a[2] ? b : a);
  return [x + Math.max(0, room / 2 - 8), y];
}
const markShape = (x, y, m, parent) => svg("path", {class:`sign${m.closed ? " closed" : ""}`, d:MARK[m.closed ? "closed" : "note"], transform:`translate(${x} ${y})`}, parent);
function showMarks(alive) {
  const all = alive && !editor ? state.marks : [], {look} = document.documentElement.dataset, key = JSON.stringify([look, all]);
  if (key === markKey) return;
  markKey = key; nameKey = null;
  const places = all.flatMap(([kind, number, closed, words]) => {
    const m = {closed, text:words};
    if (kind === "section") return plan.sections.flatMap((_, i) => sameSection(i, number) ? [[...markPlace(i), m]] : []);
    // on the side without the slanted leg
    return plan.switches.filter(v => v.address === number).flatMap(v => v.symbols.slice(0, 1).map(z => [z.x, z.y + (z.down ? -17 : 17), m]));
  });
  // a closure goes over a note
  const bands = layer => (layer === bandLayer ? all.filter(m => m[0] === "section") : all.filter(m => m[0] !== "section")).sort((a, b) => a[2] - b[2]).map(([kind, number, closed]) => svg("path", {class:`band${closed ? " closed" : ""}`, d:kind === "section" ? plan.sections.filter((_, i) => sameSection(i, number)).map(u => sectionPath(plan, u)).join("")
    : plan.switches.filter(v => v.address === number).flatMap(v => v.symbols).flatMap(m => switchLegs(plan, m).map(([x, y]) => `M${m.x} ${m.y}L${x} ${y}`)).join("")}));
  // those of switches lie over the masks, which would cut them
  for (const layer of [bandLayer, switchBands]) layer.replaceChildren(...bands(layer));
  // names avoid only what the look shows: the JOP has no marks, the IECC none for a closure
  markBoxes = look === "jop" ? [] : places.filter(([, , m]) => look !== "iecc" || !m.closed).map(([x, y]) => [x - 9, y - 9, x + 9, y + 9]);
  markLayer.replaceChildren(...places.map(([x, y, m]) => {
    const g = svg("g", m.closed ? {class:"closure"} : {});
    svg("rect", {x:x - 10, y:y - 9, width:20, height:18, class:"backdrop"}, g);
    svg("title", {}, markShape(x, y, m, g)).textContent = capital(markWords(m));
    return g;
  }));
}

/// The user writes, changes or removes the mark of a section or a switch
function editMark(kind, number) {
  const o = $("#dialog"), m = markOf(kind, number), error = html("p", {className:"error"});
  const v = kind === "switch" && plan.switches.find(v => v.address === number), what = v ? switchName(v) : sectionTitle(plan.sections[number]);
  const [label, words] = field(say("Text", "Text", "Text"), m ? m.text : "", null, {maxLength:80});
  const closed = html("input", {type:"checkbox", checked:!!m && m.closed});
  const save = async (on, text) => {
    try {
      const a = await fetch("/command", {method:"POST", headers:drivingHeaders(), body:`mark ${kind} ${number} ${on ? 1 : 0} ${text}`});
      if (a.ok) o.close(); else error.textContent = capital(await a.text());
    } catch { error.textContent = say("The program does not respond.", "Program neodpovídá.", "Das Programm antwortet nicht."); }
  };
  o.replaceChildren(html("form", {onsubmit:e => { e.preventDefault(); save(closed.checked, words.value.trim()); }},
    html("h3", {textContent:say(`Note: ${what}`, `Štítek: ${what}`, `Hinweis: ${what}`)}), label,
    ...(v && v.undriven ? [] : [html("label", {className:"inline"}, closed, v ? say("Close it in the present position, nobody can move it", "Uzavřít v téhle poloze, nikdo ji nepřestaví", "In dieser Stellung sperren, niemand kann sie stellen")
      : say("Close the track, no train route can lead there", "Výluka, nepovede sem žádná jízdní cesta", "Gleis sperren, keine Fahrstraße kann dorthin führen"))]),
    html("div", {className:"actions"}, error,
      ...(m ? [html("button", {type:"button", className:"danger", textContent:say("Remove", "Odstranit", "Entfernen"), onclick:() => save(false, "")})] : []),
      html("button", {type:"button", textContent:say("Cancel", "Zrušit", "Abbrechen"), onclick:() => o.close()}),
      html("button", {className:"primary", textContent:say("Save", "Uložit", "Speichern")}))));
  o.showModal();
}
const noteWord = () => say("Note…", "Štítek…", "Hinweis…");

// the right button on a track or a switch
$("#plan").addEventListener("contextmenu", e => {
  const g = e.target instanceof Element && e.target.closest("[data-list=sections],[data-list=switches]");
  if (!g || editor || timetable || placing.address !== null) return;
  e.preventDefault();
  const i = +g.dataset.i;
  if (g.dataset.list === "sections") editMark("section", i); else editMark("switch", plan.switches[i].address);
});

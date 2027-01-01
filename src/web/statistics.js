"use strict";
// The window "Statistics": what is on the plan, how long it would be in reality, and what has
// happened on the layout since the counting began, see controller/statistics.rs.

/// Of the model in metres, of the real railway in metres or kilometres
function lengthText(cm) {
  const m = cm / 100, number = (n, digits) => n.toLocaleString(LOCALE, {maximumFractionDigits:digits});
  return m < 1000 ? `${number(m, m < 100 ? 1 : 0)} m` : `${number(m / 1000, m < 100000 ? 1 : 0)} km`;
}
function durationText(seconds) {
  const s = Math.round(seconds), min = Math.floor(s / 60), h = Math.floor(min / 60);
  return s < 60 ? `${s} s` : h ? `${h.toLocaleString(LOCALE)} h ${min % 60} min` : `${min} min`;
}
/// Parts of one track may have the same sensor, then they are one section
function countedSections() {
  const all = new Map();
  for (const u of plan.sections) {
    if (!u.sensor) continue;
    const s = all.get(u.sensor) || {sensor:u.sensor, name:trackName(u.sensor), station:u.station, length:0, known:true};
    if (u.length) s.length += u.length; else s.known = false;
    all.set(u.sensor, s);
  }
  return [...all.values()];
}

let statisticsView = null;
function openStatistics() {
  const o = $("#dialog"), view = {data:null, timer:0, tables:[]};
  const part = draw => { const box = html("div"); view.tables.push({box, draw, key:""}); return box; };
  const scale = html("label", {className:"inline"}, say("Scale of the layout", "Měřítko kolejiště", "Maßstab der Anlage"), scaleChoice(() => refreshStatistics()));
  const since = html("span", {className:"since"});
  const again = html("button", {type:"button", className:"danger", textContent:say("Reset", "Vynulovat", "Zurücksetzen"), onclick:async () => {
    if (!again.dataset.sure) { again.dataset.sure = 1; again.textContent = say("Really reset?", "Opravdu vynulovat?", "Wirklich zurücksetzen?"); return; }
    delete again.dataset.sure; again.textContent = say("Reset", "Vynulovat", "Zurücksetzen");
    if (await command("count-again")) { toast(say("Hradlo counts again from zero.", "Hradlo počítá znovu od nuly.", "Hradlo zählt wieder ab null.")); loadStatistics(); }
  }});
  const close = html("button", {type:"button", className:"primary", textContent:say("Close", "Zavřít", "Schließen"), onclick:() => o.close()});
  view.since = since;
  statisticsView = view;
  o.replaceChildren(html("div", {className:"vehicle statistics"}, html("div", {className:"head"}, html("h3", {textContent:say("Statistics", "Statistiky", "Statistik")}), since),
    ...formTabs([
      [say("Overview", "Přehled", "Übersicht"), [part(overviewTable), scale]],
      [say("Sections", "Úseky", "Abschnitte"), [part(sectionTable)]],
      [say("Switches", "Výhybky", "Weichen"), [part(switchTable)]],
    ]),
    html("div", {className:"actions"}, again, close)));
  refreshStatistics();
  o.showModal();
  close.focus();
  loadStatistics();
}
async function loadStatistics() {
  const view = statisticsView;
  if (!view) return;
  clearTimeout(view.timer);
  try { view.data = await (await fetch("/statistics")).json(); } catch { /* the bar above the plan says that the program does not respond */ }
  if (statisticsView !== view) return;
  refreshStatistics();
  view.timer = setTimeout(loadStatistics, 1000);
}
function refreshStatistics() {
  const view = statisticsView;
  if (!view) return;
  const data = view.data || {since:0, sections:{}, switches:{}};
  text(view.since, data.since ? say(`Counted since ${new Date(data.since).toLocaleDateString(LOCALE)}`, `Počítá se od ${new Date(data.since).toLocaleDateString(LOCALE)}`, `Gezählt seit ${new Date(data.since).toLocaleDateString(LOCALE)}`) : "");
  // drawn again only after a change, so that the focus and a marked text stay
  for (const t of view.tables) t.draw(t, data);
}
const changed = (t, key) => { const k = JSON.stringify(key); if (t.key === k) return false; t.key = k; return true; };

function overviewTable(t, data) {
  const all = countedSections(), measured = all.filter(s => s.known), {scale} = state.upkeep;
  const total = measured.reduce((n, s) => n + s.length, 0), longest = measured.reduce((a, s) => !a || s.length > a.length ? s : a, null);
  const ridden = measured.reduce((n, s) => n + s.length * (data.sections[s.sensor] || [0])[0], 0);
  const moves = plan.switches.reduce((n, v) => n + (data.switches[v.address] || 0), 0), losses = all.reduce((n, s) => n + (data.sections[s.sensor] || [0, 0, 0])[2], 0);
  const stations = [...new Set(measured.map(s => s.station).filter(Boolean))].sort((a, b) => a.localeCompare(b, LOCALE)).map(name => [name, measured.filter(s => s.station === name).reduce((n, s) => n + s.length, 0)]);
  const counts = [[say("Sections", "Úseky", "Abschnitte"), all.length], [say("Switches", "Výhybky", "Weichen"), plan.switches.length], [say("Signals", "Návěstidla", "Signale"), drawnSignals(plan).length],
    [say("Locomotives", "Lokomotivy", "Loks"), plan.locomotives.length], [say("Timetables", "Jízdní řády", "Fahrpläne"), plan.trains.length]];
  if (!changed(t, [counts, total, longest, ridden, moves, losses, stations, scale, measured.length])) return;
  const line = (name, cm) => html("tr", {}, html("td", {textContent:name}), html("td", {className:"num", textContent:lengthText(cm)}), ...(scale ? [html("td", {className:"num", textContent:lengthText(cm * scale)})] : []));
  const head = name => html("tr", {}, html("th", {textContent:name}), html("th", {className:"num", textContent:say("Model", "Model", "Modell")}), ...(scale ? [html("th", {className:"num", textContent:say("In reality", "Ve skutečnosti", "In Wirklichkeit")})] : []));
  const number = (name, n) => html("div", {className:"between"}, html("span", {textContent:name}), html("b", {textContent:n.toLocaleString(LOCALE)}));
  t.box.replaceChildren(html("div", {className:"counts"}, ...counts.map(c => number(...c))),
    ...(total ? [html("table", {}, html("thead", {}, head(say("Length", "Délka", "Länge"))), html("tbody", {}, line(measured.length < all.length ? say("Sections with a length", "Úseky se zadanou délkou", "Abschnitte mit Länge") : say("All sections", "Všechny úseky", "Alle Abschnitte"), total),
      line(say(`The longest one: ${longest.name}`, `Nejdelší: ${longest.name}`, `Der längste: ${longest.name}`), longest.length), ...stations.map(s => line(...s)),
      line(say("Covered by trains", "Ujely vlaky", "Von Zügen gefahren"), ridden)))] : []),
    ...(measured.length < all.length ? [html("p", {textContent:say(`${measured.length} of ${all.length} sections have a length. It is entered in "Edit plan".`, `Délku má ${measured.length} z ${all.length} úseků. Zadává se v „Upravit plán“.`, `${measured.length} von ${all.length} Abschnitten haben eine Länge. Sie wird unter „Gleisplan bearbeiten“ eingetragen.`)})] : []),
    html("div", {className:"counts"}, number(say("Movements of switches", "Přestavení výhybek", "Umstellungen der Weichen"), moves), number(say("Short losses of contact", "Krátké výpadky kontaktu", "Kurze Kontaktverluste"), losses)));
}

/// A table sorted by a click on the head of a column. `columns` are [name, value of a row, its text].
function sortedTable(t, columns, rows, empty) {
  t.by ??= {column:columns.length > 3 ? 1 : 2, down:true};
  if (!changed(t, [t.by, rows.map(r => columns.map(c => (c[2] || c[1])(r)))])) return;
  if (!rows.length) return t.box.replaceChildren(html("p", {textContent:empty}));
  const {column, down} = t.by, value = columns[column][1], compare = (a, b) => typeof a === "string" ? a.localeCompare(b, LOCALE, {numeric:true}) : a - b;
  const sorted = [...rows].sort((a, b) => (down ? -1 : 1) * compare(value(a), value(b)) || compare(columns[0][1](a), columns[0][1](b)));
  const focused = [...t.box.querySelectorAll("th button")].indexOf(document.activeElement);
  const heads = columns.map(([name, , , title], i) => {
    const th = html("th", {className:i ? "num" : ""}, html("button", {type:"button", title:title || "", textContent:name, onclick:() => {
      // names begin with A, numbers with the highest one
      t.by = {column:i, down:i === column ? !down : typeof columns[i][1](rows[0]) !== "string"};
      refreshStatistics();
    }}));
    if (i === column) th.firstChild.append(icon("up"));
    th.setAttribute("aria-sort", i !== column ? "none" : down ? "descending" : "ascending");
    return th;
  });
  t.box.replaceChildren(html("table", {}, html("thead", {}, html("tr", {}, ...heads)), html("tbody", {}, ...sorted.map(r => html("tr", {}, ...columns.map(([, get, shown], i) => html("td", {className:i ? "num" : "", textContent:shown ? shown(r) : get(r).toLocaleString(LOCALE)})))))));
  if (focused >= 0) heads[focused].firstChild.focus();
}
function sectionTable(t, data) {
  const of = s => data.sections[s.sensor] || [0, 0, 0];
  sortedTable(t, [[say("Section", "Úsek", "Abschnitt"), s => s.name], [say("Trains", "Vlaky", "Züge"), s => of(s)[0], , say("How many times a train came", "Kolikrát přijel vlak", "Wie oft ein Zug kam")],
    [say("Occupied", "Obsazeno", "Besetzt"), s => of(s)[1], s => durationText(of(s)[1])],
    [say("Losses", "Výpadky", "Ausfälle"), s => of(s)[2], , say("Short losses of contact", "Krátké výpadky kontaktu", "Kurze Kontaktverluste")]],
  countedSections(), say("No section of the plan has a sensor.", "Žádný úsek plánu nemá snímač.", "Kein Abschnitt des Gleisplans hat einen Melder."));
}
function switchTable(t, data) {
  sortedTable(t, [[say("Switch", "Výhybka", "Weiche"), v => switchName(v)], [say("Address", "Adresa", "Adresse"), v => v.address, v => `${v.address}`], [say("Movements", "Přestavení", "Umstellungen"), v => data.switches[v.address] || 0]],
    plan.switches, say("There are no switches on the plan.", "Na plánku nejsou žádné výhybky.", "Im Gleisplan sind keine Weichen."));
}
$("#statistics").onclick = openStatistics;
$("#dialog").addEventListener("close", () => { if (statisticsView) clearTimeout(statisticsView.timer); statisticsView = null; });

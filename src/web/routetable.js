"use strict";
// Table of train routes in the editor, instead of its form: all routes that Hradlo finds in the plan as it is
// drawn now, by the place where they start. The user refuses single ones or lets the program use only those
// that are approved. It is a change of the plan like any other, so it can be undone and is saved with it;
// the rules are in route_table.rs.

/// Answer of the program for the plan `of`: {routes, refused, keys}, `drawn` = the same plan without decisions
let routeData = null, routeWait = null;
/// Key of the route shown on the plan, and what is written in the search field
let shownRoute = null, routeFilter = "";

const savedDecisions = () => new Map(((editor.p.route_table || {}).decisions || []).map(d => [JSON.stringify(d.route), d]));
const approvedOnly = () => !!(editor.p.route_table || {}).approved_only;
/// Decisions do not change which routes are in the drawing
const withoutDecisions = p => JSON.stringify({...p, route_table:null});
/// Each route once; the way back from a section farther belongs to the ordinary one
function tableRoutes() {
  const all = new Map(), saved = savedDecisions();
  for (const [list, own] of [[routeData.routes, routeData.keys[0]], [routeData.refused, routeData.keys[1]]]) list.forEach((r, i) => {
    const id = JSON.stringify(own[i]), known = all.get(id);
    if (!known || r.approach && !known.r.approach) all.set(id, {id, key:own[i], r, decided:(saved.get(id) || {}).allowed, conditions:(saved.get(id) || {}).conditions || [], unused:list === routeData.refused});
  });
  // a refused route keeps its place among the others
  return [...all.values()].sort((a, b) => a.r.signal - b.r.signal || a.r.target - b.r.target);
}
const isAllowed = e => e.decided ?? !approvedOnly();
/// Kinds of conditions as in route_table.rs: what is stored for the chosen switch or section, and its text
const conditionKinds = () => [
  ["straight", say("Switch straight", "Výhybka přímo", "Weiche gerade"), editor.p.switches.filter(v => !v.undriven).map(v => v.address), a => ({switch:[a, true]})],
  ["diverging", say("Switch diverging", "Výhybka odbočkou", "Weiche abzweigend"), editor.p.switches.filter(v => !v.undriven).map(v => v.address), a => ({switch:[a, false]})],
  ["free", say("Free section", "Volný úsek", "Freier Abschnitt"), tableSensors(), s => ({free:s})],
  ["occupied", say("Occupied section", "Obsazený úsek", "Besetzter Abschnitt"), tableSensors(), s => ({occupied:s})],
  ["consent", say("Line", "Trať", "Strecke"), (editor.p.arrows || []).some(a => a.consent) || state && state.lines.length ? [0] : [], () => "consent"]];
const tableSensors = () => [...new Set(editor.p.sections.map(u => u.sensor).filter(Boolean))];
const sensorName = sensor => (editor.p.sections.find(u => u.sensor === sensor) || {}).name || say(`section ${sensor}`, `úsek ${sensor}`, `Abschnitt ${sensor}`);
const switchTitle = address => { const v = editor.p.switches.find(v => v.address === address); return v ? switchName(v) : `${address}`; };
const conditionText = c => c === "consent" ? say("consent given before", "souhlas udělený předem", "Erlaubnis vorher erteilt") : c.switch ? `${switchTitle(c.switch[0])} ${positionLabel(c.switch[1])}` : c.free ? say(`${sensorName(c.free)} free`, `${sensorName(c.free)} volný`, `${sensorName(c.free)} frei`) : say(`${sensorName(c.occupied)} occupied`, `${sensorName(c.occupied)} obsazený`, `${sensorName(c.occupied)} besetzt`);
const routePlace = (place, fallback) => place.signal ?? place.track ?? (place.sensor ? sensorName(place.sensor) : fallback.name || say("without a name", "bez názvu", "ohne Namen"));
const startName = e => { const n = editor.p.signals[e.r.signal] || {}; return e.key.from.signal ? n.name : `${routePlace(e.key.from, n)} ${SIDES[e.key.left ? 0 : 1][1]}`; };
const targetOf = e => routePlace(e.key.to, editor.p.sections[e.r.target] || {});
const switchesOf = e => e.key.switches.map(([address, straight]) => `${switchTitle(address)} ${positionLabel(straight)}`).join(", ");

/// Draws the chosen route over the plan
function previewRoute() {
  const e = editor && editor.table && routeData && routeData.drawn === withoutDecisions(editor.p) && shownRoute ? tableRoutes().find(e => e.id === shownRoute) : null;
  document.querySelectorAll("#plan .routepreview").forEach(g => g.remove());
  if (!e) return;
  const g = svg("g", {class:"routepreview", "pointer-events":"none"}, canvas);
  for (const p of e.r.parts) svg("path", {d:linesPath(p.lines)}, g);
  nameLayer.before(g);
}
function showInTable(e) {
  shownRoute = e.id;
  renderRouteTable();
  const last = e.r.parts[e.r.parts.length - 1].lines;
  showPlace(last[last.length - 1][0]);
}
/// Writes the table into the plan. `choices` and `conditions` are changes by the key of the route. A route that
/// nobody has decided about stays so, unless the approval has just been turned on.
function decide({choices = new Map(), conditions = new Map(), approved = approvedOnly()}) {
  const all = tableRoutes(), ids = new Set(all.map(e => e.id)), turnedOn = approved && !approvedOnly();
  const lost = [...savedDecisions()].filter(([id]) => !ids.has(id)).map(([, d]) => d);
  const decisions = all.flatMap(e => {
    const known = choices.get(e.id) ?? e.decided, own = conditions.get(e.id) ?? e.conditions;
    if (known === undefined && !turnedOn && !own.length) return [];
    return [{route:e.key, allowed:known ?? isAllowed(e), conditions:own}];
  }).filter(d => approved || !d.allowed || d.conditions.length);
  editor.change(p => p.route_table = {approved_only:approved, decisions:[...lost, ...decisions]});
}
const chooseRoutes = (list, allowed) => decide({choices:new Map(list.map(e => [e.id, allowed]))});
const setConditions = (e, list) => decide({conditions:new Map([[e.id, list]])});
/// Conditions of the shown route and a list from which another one is added
function conditionForm(e, isNew) {
  const list = e.conditions, name = say("Add a condition…", "Přidat podmínku…", "Bedingung hinzufügen…");
  const add = html("select", {ariaLabel:name, onchange:() => {
    const [kind, n] = add.value.split(" "), c = conditionKinds().find(k => k[0] === kind)[3](+n), same = x => c.switch ? x.switch && x.switch[0] === c.switch[0] : JSON.stringify(x) === JSON.stringify(c);
    // one switch can not have two positions
    setConditions(e, [...list.filter(x => !same(x)), c]);
  }}, html("option", {value:"", textContent:name}), ...conditionKinds().filter(k => k[2].length).map(([kind, title, all]) => html("optgroup", {label:title}, ...all.map(n => html("option", {value:`${kind} ${n}`, textContent:kind === "consent" ? conditionText("consent") : kind === "free" || kind === "occupied" ? sensorName(n) : switchTitle(n)})))));
  add.dataset.focus = "condition";
  return html("div", {className:"conditions"}, ...(isNew ? [html("button", {type:"button", textContent:say("Do not use it", "Nepoužívat", "Nicht verwenden"), onclick:() => chooseRoutes([e], false)})] : []), ...list.map((c, i) => html("div", {}, html("span", {textContent:conditionText(c)}), iconButton("close", say("Remove the condition", "Odebrat podmínku", "Bedingung entfernen"), () => setConditions(e, list.filter((_, k) => k !== i))))), add);
}
/// Asks for the routes of the plan as it is drawn now
async function findTableRoutes(drawn) {
  const of = JSON.stringify(editor.p), asked = editor;
  if (routeWait === of) return;
  routeWait = of;
  const o = await fetch("/routes", {method:"POST", headers:{"X-Hradlo-Panel":"1"}, body:of}).catch(() => null), answer = o && await o.text().catch(() => null);
  if (routeWait === of) routeWait = null;
  if (editor !== asked || !editor.table || of !== JSON.stringify(editor.p)) return;
  routeData = {of, drawn, ...(o && o.ok && answer ? JSON.parse(answer) : {routes:[], refused:[], keys:[[], []], error:answer || say("The program does not respond.", "Program neodpovídá.", "Das Programm antwortet nicht.")})};
  renderRouteTable();
}
function renderRouteTable() {
  const box = $("#routeTable"), open = !!editor && editor.table;
  box.hidden = !open;
  if (!open) { box.replaceChildren(); routeData = shownRoute = null; routeFilter = ""; return; }
  const drawn = withoutDecisions(editor.p), exact = !!routeData && routeData.of === JSON.stringify(editor.p);
  if (!exact) findTableRoutes(drawn);
  // after a change of the drawing the old list stays until the new one comes
  if (!routeData || routeData.drawn !== drawn) return;
  const top = box.scrollTop, focused = box.contains(document.activeElement) ? document.activeElement.dataset.focus : null, caret = focused === "search" ? document.activeElement.selectionStart : null;
  const all = tableRoutes(), words = routeFilter.trim().toLocaleLowerCase(LOCALE), allowed = all.filter(isAllowed).length;
  const list = all.filter(e => !words || `${startName(e)} ${targetOf(e)}`.toLocaleLowerCase(LOCALE).includes(words));
  // a box for more routes: ticked, empty, or a dash when only some are allowed
  const several = (list, focus, name) => {
    const c = html("input", {type:"checkbox", onchange:() => chooseRoutes(list, c.checked), ariaLabel:name}), n = list.filter(isAllowed).length;
    c.checked = n === list.length; c.indeterminate = n > 0 && n < list.length; c.dataset.focus = focus;
    return c;
  };
  const groups = new Map();
  for (const e of list) { const id = JSON.stringify([e.key.from, e.key.left]); groups.set(id, [...(groups.get(id) || []), e]); }
  const row = e => {
    const c = html("input", {type:"checkbox", checked:isAllowed(e), ariaLabel:`${startName(e)} → ${targetOf(e)}`, onchange:() => { showInTable(e); chooseRoutes([e], c.checked); }});
    c.dataset.focus = `c${e.id}`;
    const notes = [e.key.early ? say("shunting just behind the switch, only \"Send…\" uses it", "posun těsně za výhybku, používá ho jen „Poslat…“", "Rangieren bis knapp hinter die Weiche, nur für „Senden…“") : e.key.shunting ? say("shunting", "posun", "Rangieren") : "", switchesOf(e)].filter(Boolean).join(" · ");
    const unused = e.unused && e.decided, more = e.id === shownRoute ? "" : e.conditions.map(conditionText).join(", ");
    const isNew = approvedOnly() && e.decided === undefined;
    const show = html("button", {type:"button", className:"plain", title:say("Show on the plan", "Ukázat na plánku", "Im Gleisplan zeigen"), onclick:() => showInTable(e)},
      html("span", {textContent:targetOf(e)}), ...(isNew ? [html("em", {textContent:say("not approved yet", "ještě neschválená", "noch nicht freigegeben")})] : []), ...(unused && exact ? [html("em", {textContent:say("not used, a condition can not be met", "nepoužívá se, podmínku nejde splnit", "nicht verwendet, eine Bedingung ist nicht erfüllbar")})] : []),
      ...(notes ? [html("small", {textContent:notes})] : []), ...(more ? [html("small", {textContent:say(`Conditions: ${more}`, `Podmínky: ${more}`, `Bedingungen: ${more}`)})] : []));
    show.dataset.focus = `s${e.id}`;
    const li = html("li", {className:e.id === shownRoute ? "shown" : ""}, c, show, ...(e.id === shownRoute ? [conditionForm(e, isNew)] : []));
    li.dataset.route = e.id;
    return li;
  };
  const only = html("input", {type:"checkbox", checked:approvedOnly(), onchange:() => decide({approved:only.checked})});
  only.dataset.focus = "only";
  const search = html("input", {type:"search", value:routeFilter, placeholder:say("Search by a signal or a track", "Hledat podle návěstidla nebo koleje", "Nach Signal oder Gleis suchen"), ariaLabel:say("Search by a signal or a track", "Hledat podle návěstidla nebo koleje", "Nach Signal oder Gleis suchen"), oninput:() => { routeFilter = search.value; renderRouteTable(); }});
  search.dataset.focus = "search";
  box.replaceChildren(
    html("div", {className:"top"}, html("h2", {textContent:say("Train routes", "Jízdní cesty", "Fahrstraßen")}), iconButton("close", say("Close", "Zavřít", "Schließen"), () => editor.showTable(false))),
    html("div", {className:"choices"},
      html("label", {className:"check"}, only, html("span", {textContent:say("Use only approved routes", "Používat jen schválené cesty", "Nur freigegebene Fahrstraßen verwenden")})),
      html("p", {textContent:approvedOnly() ? say("A route that appears after a change of the plan waits until you tick it here.", "Cesta, která přibude po změně plánu, čeká, až ji tady zaškrtnete.", "Eine Fahrstraße, die nach einer Änderung des Gleisplans dazukommt, wartet, bis Sie sie hier anhaken.")
        : say("Hradlo finds the routes in the plan. It does not set those that you untick.", "Cesty najde Hradlo v plánu. Ty, u kterých zrušíte zaškrtnutí, nestaví.", "Hradlo findet die Fahrstraßen im Gleisplan. Die nicht angehakten stellt es nicht ein.")}),
      search,
      ...(list.length ? [html("label", {className:"check"}, several(list, "all"), html("span", {textContent:words ? say("All found", "Všechny nalezené", "Alle gefundenen") : say("All routes", "Všechny cesty", "Alle Fahrstraßen")}), html("span", {className:"count", textContent:say(`${allowed} of ${all.length} allowed`, `povoleno ${allowed} z ${all.length}`, `${allowed} von ${all.length} zugelassen`)}))] : [])),
    ...[...groups].flatMap(([id, own]) => [
      html("h3", {}, html("label", {className:"check"}, several(own, `g${id}`), html("span", {textContent:`${own[0].key.from.signal ? say("Signal ", "Návěstidlo ", "Signal ") : ""}${startName(own[0])}`}))),
      html("ul", {}, ...own.map(row))]),
    ...(list.length ? [] : [html("p", {className:"empty", textContent:routeData.error ? capital(routeData.error) : all.length ? say("Nothing found.", "Nic nenalezeno.", "Nichts gefunden.") : say("There are no routes on the plan.", "Na plánku nejsou žádné cesty.", "Im Gleisplan gibt es keine Fahrstraßen.")})]));
  box.scrollTop = top;
  const again = focused && [...box.querySelectorAll("[data-focus]")].find(e => e.dataset.focus === focused);
  if (again) { again.focus({preventScroll:true}); if (caret !== null) again.setSelectionRange(caret, caret); }
  previewRoute();
}
/// Is there a route from the chosen start to the track that the user has refused?
const isRefused = section => refusedRoutes.some(r => r.shunting === shunts && !r.early && isFromStart(r) && sameSection(r.target, section));

// --- changes of the plan in the editor
/// How a decision names a track or a signal, the same as in route_table.rs
const placeAt = ([x, y]) => ({at:[Math.round(x), Math.round(y)]});
const placeOfSection = (p, u) => u.sensor ? {sensor:u.sensor} : u.name && p.sections.filter(o => o.name === u.name).length === 1 ? {track:u.name} : placeAt(u.lines.flat()[0] || [0, 0]);
const placeOfSignal = (p, n) => n.name && p.signals.filter(o => o.name === n.name).length === 1 ? {signal:n.name} : placeAt([n.x, n.y]);
/// Names, sensors and addresses changed in one step belong to the same things as before it
function keepDecisions(before, p) {
  const t = p.route_table;
  if (!t || !t.decisions.length) return;
  const places = new Map(), still = new Set(), addresses = new Map();
  for (const [list, place] of [["sections", placeOfSection], ["signals", placeOfSignal]]) {
    const now = p[list].map(x => JSON.stringify(place(p, x)));
    now.forEach(id => still.add(id));
    if (before[list].length === p[list].length) before[list].forEach((x, i) => { const old = JSON.stringify(place(before, x)); if (old !== now[i] && !places.has(old)) places.set(old, now[i]); });
  }
  if (before.switches.length === p.switches.length) before.switches.forEach((v, i) => { if (v.address !== p.switches[i].address) addresses.set(v.address, p.switches[i].address); });
  if (!places.size && !addresses.size) return;
  // one part of a divided track got another sensor: the decision stays with the other part
  const moved = place => { const id = JSON.stringify(place); return places.has(id) && !still.has(id) ? JSON.parse(places.get(id)) : place; };
  const sensorNow = sensor => moved({sensor}).sensor ?? sensor;
  for (const {route, conditions = []} of t.decisions) {
    for (const c of conditions) {
      if (c.switch) c.switch[0] = addresses.get(c.switch[0]) ?? c.switch[0];
      for (const k of ["free", "occupied"]) if (c[k]) c[k] = sensorNow(c[k]);
    }
    route.from = moved(route.from); route.to = moved(route.to);
    route.switches = route.switches.map(([a, straight]) => [addresses.get(a) ?? a, straight]).sort((a, b) => a[0] - b[0] || a[1] - b[1]);
  }
}

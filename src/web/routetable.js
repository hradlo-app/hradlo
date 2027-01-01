"use strict";
// Table of train routes in a column beside the plan: all routes that Hradlo has found in the drawing,
// by the place where they start. The user refuses single ones or lets the program use only those
// that are approved. Nothing changes before "Save"; the rules are in route_table.rs.

let routeTableOpen = false;
/// What is not saved yet, by the key of the route as a text: `choices` = ticked or not, `conditions`
let routeDraft = null;
/// Key of the route shown on the plan, and what is written in the search field
let shownRoute = null, routeFilter = "";

const savedDecisions = () => new Map(((plan.route_table || {}).decisions || []).map(d => [JSON.stringify(d.route), d]));
const newDraft = () => ({approved:approvedOnly(), choices:new Map(), conditions:new Map()});
const approvedOnly = () => routeDraft ? routeDraft.approved : !!(plan.route_table || {}).approved_only;
/// Each route once; the way back from a section farther belongs to the ordinary one
function tableRoutes() {
  const all = new Map(), saved = savedDecisions();
  for (const [list, own] of [[routes, routeKeys[0]], [refusedRoutes, routeKeys[1]]]) list.forEach((r, i) => {
    const id = JSON.stringify(own[i]), known = all.get(id);
    if (!known || r.approach && !known.r.approach) all.set(id, {id, key:own[i], r, decided:(saved.get(id) || {}).allowed, conditions:(saved.get(id) || {}).conditions || [], unused:list === refusedRoutes});
  });
  // a refused route keeps its place among the others
  return [...all.values()].sort((a, b) => a.r.signal - b.r.signal || a.r.target - b.r.target);
}
const isAllowed = e => (routeDraft && routeDraft.choices.get(e.id)) ?? e.decided ?? !approvedOnly();
const conditionsOf = e => (routeDraft && routeDraft.conditions.get(e.id)) ?? e.conditions;
/// Kinds of conditions as in route_table.rs: what is stored for the chosen switch or section, and its text
const conditionKinds = () => [
  ["straight", say("Switch straight", "Výhybka přímo", "Weiche gerade"), plan.switches.filter(v => !v.undriven).map(v => v.address), a => ({switch:[a, true]})],
  ["diverging", say("Switch diverging", "Výhybka odbočkou", "Weiche abzweigend"), plan.switches.filter(v => !v.undriven).map(v => v.address), a => ({switch:[a, false]})],
  ["free", say("Free section", "Volný úsek", "Freier Abschnitt"), countedSections().map(s => s.sensor), s => ({free:s})],
  ["occupied", say("Occupied section", "Obsazený úsek", "Besetzter Abschnitt"), countedSections().map(s => s.sensor), s => ({occupied:s})],
  ["consent", say("Line", "Trať", "Strecke"), (plan.arrows || []).some(a => a.consent) || state && state.lines.length ? [0] : [], () => "consent"]];
const switchTitle = address => { const v = plan.switches.find(v => v.address === address); return v ? switchName(v) : `${address}`; };
const conditionText = c => c === "consent" ? say("consent given before", "souhlas udělený předem", "Erlaubnis vorher erteilt") : c.switch ? `${switchTitle(c.switch[0])} ${positionLabel(c.switch[1])}` : c.free ? say(`${trackName(c.free)} free`, `${trackName(c.free)} volný`, `${trackName(c.free)} frei`) : say(`${trackName(c.occupied)} occupied`, `${trackName(c.occupied)} obsazený`, `${trackName(c.occupied)} besetzt`);
const routePlace = (place, fallback) => place.signal ?? place.track ?? (place.sensor ? trackName(place.sensor) : fallback.name || say("without a name", "bez názvu", "ohne Namen"));
const startName = e => { const n = plan.signals[e.r.signal]; return e.key.from.signal ? n.name : `${routePlace(e.key.from, n)} ${n.left ? SIDES[0][1] : SIDES[1][1]}`; };
const targetOf = e => routePlace(e.key.to, plan.sections[e.r.target]);
const switchesOf = e => e.key.switches.map(([address, straight]) => `${switchTitle(address)} ${positionLabel(straight)}`).join(", ");

/// Draws the chosen route over the plan
function previewRoute() {
  const e = routeTableOpen && !editor && plan && shownRoute ? tableRoutes().find(e => e.id === shownRoute) : null;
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
function chooseRoutes(list, allowed) {
  routeDraft ??= newDraft();
  for (const e of list) routeDraft.choices.set(e.id, allowed);
  renderRouteTable();
}
function setConditions(e, list) {
  routeDraft ??= newDraft();
  routeDraft.conditions.set(e.id, list);
  renderRouteTable();
}
/// Conditions of the shown route and a list from which another one is added
function conditionForm(e) {
  const list = conditionsOf(e), name = say("Add a condition…", "Přidat podmínku…", "Bedingung hinzufügen…");
  const add = html("select", {ariaLabel:name, onchange:() => {
    const [kind, n] = add.value.split(" "), c = conditionKinds().find(k => k[0] === kind)[3](+n), same = x => c.switch ? x.switch && x.switch[0] === c.switch[0] : JSON.stringify(x) === JSON.stringify(c);
    // one switch can not have two positions
    setConditions(e, [...list.filter(x => !same(x)), c]);
  }}, html("option", {value:"", textContent:name}), ...conditionKinds().filter(k => k[2].length).map(([kind, title, all]) => html("optgroup", {label:title}, ...all.map(n => html("option", {value:`${kind} ${n}`, textContent:kind === "consent" ? conditionText("consent") : kind === "free" || kind === "occupied" ? trackName(n) : switchTitle(n)})))));
  add.dataset.focus = "condition";
  return html("div", {className:"conditions"}, ...list.map((c, i) => html("div", {}, html("span", {textContent:conditionText(c)}), iconButton("close", say("Remove the condition", "Odebrat podmínku", "Bedingung entfernen"), () => setConditions(e, list.filter((_, k) => k !== i))))), add);
}
async function saveRouteTable() {
  const p = copy(plan), all = tableRoutes(), approved = approvedOnly();
  // what is ticked now counts for every route, so later only a really new one waits for a decision;
  // without the approval only refused routes have to be remembered
  const decisions = all.filter(e => approved || e.decided !== undefined || !isAllowed(e) || conditionsOf(e).length).map(e => ({route:e.key, allowed:isAllowed(e), conditions:conditionsOf(e)}));
  p.route_table = {approved_only:approved, decisions};
  const error = await savePlan(p);
  if (error) return toast(say("Not saved: ", "Neuloženo: ", "Nicht gespeichert: ") + error);
  routeDraft = null;
  renderRouteTable();
  toast(say("Train routes are saved.", "Jízdní cesty jsou uložené.", "Die Fahrstraßen sind gespeichert."));
}
function renderRouteTable() {
  const box = $("#routeTable");
  box.hidden = !routeTableOpen;
  document.body.classList.toggle("tabled", routeTableOpen);
  if (!routeTableOpen || !plan) { box.replaceChildren(); return previewRoute(); }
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
    const unused = e.unused && e.decided, more = e.id === shownRoute ? "" : conditionsOf(e).map(conditionText).join(", ");
    const isNew = approvedOnly() && e.decided === undefined && !(routeDraft && routeDraft.choices.has(e.id));
    const show = html("button", {type:"button", className:"plain", title:say("Show on the plan", "Ukázat na plánku", "Im Gleisplan zeigen"), onclick:() => showInTable(e)},
      html("span", {textContent:targetOf(e)}), ...(isNew ? [html("em", {textContent:say("not approved yet", "ještě neschválená", "noch nicht freigegeben")})] : []), ...(unused && !routeDraft ? [html("em", {textContent:say("not used, a condition can not be met", "nepoužívá se, podmínku nejde splnit", "nicht verwendet, eine Bedingung ist nicht erfüllbar")})] : []),
      ...(notes ? [html("small", {textContent:notes})] : []), ...(more ? [html("small", {textContent:say(`Conditions: ${more}`, `Podmínky: ${more}`, `Bedingungen: ${more}`)})] : []));
    show.dataset.focus = `s${e.id}`;
    const li = html("li", {className:e.id === shownRoute ? "shown" : ""}, c, show, ...(e.id === shownRoute ? [conditionForm(e)] : []));
    li.dataset.route = e.id;
    return li;
  };
  const only = html("input", {type:"checkbox", checked:approvedOnly(), onchange:() => {
    // what is allowed now stays ticked, so that turning it on does not stop the layout
    const now = all.filter(e => e.decided === undefined && !(routeDraft && routeDraft.choices.has(e.id))).map(e => [e, isAllowed(e)]);
    routeDraft ??= newDraft();
    routeDraft.approved = only.checked;
    for (const [e, was] of now) routeDraft.choices.set(e.id, was);
    renderRouteTable();
  }});
  only.dataset.focus = "only";
  const search = html("input", {type:"search", value:routeFilter, placeholder:say("Search by a signal or a track", "Hledat podle návěstidla nebo koleje", "Nach Signal oder Gleis suchen"), ariaLabel:say("Search by a signal or a track", "Hledat podle návěstidla nebo koleje", "Nach Signal oder Gleis suchen"), oninput:() => { routeFilter = search.value; renderRouteTable(); }});
  search.dataset.focus = "search";
  box.replaceChildren(
    html("div", {className:"top"}, html("h2", {textContent:say("Train routes", "Jízdní cesty", "Fahrstraßen")}), iconButton("close", say("Close", "Zavřít", "Schließen"), () => showRouteTable(false))),
    html("div", {className:"choices"},
      html("label", {className:"check"}, only, html("span", {textContent:say("Use only approved routes", "Používat jen schválené cesty", "Nur freigegebene Fahrstraßen verwenden")})),
      html("p", {textContent:approvedOnly() ? say("A route that appears after a change of the plan waits until you tick it here.", "Cesta, která přibude po změně plánu, čeká, až ji tady zaškrtnete.", "Eine Fahrstraße, die nach einer Änderung des Gleisplans dazukommt, wartet, bis Sie sie hier anhaken.")
        : say("Hradlo finds the routes in the plan. It does not set those that you untick.", "Cesty najde Hradlo v plánu. Ty, u kterých zrušíte zaškrtnutí, nestaví.", "Hradlo findet die Fahrstraßen im Gleisplan. Die nicht angehakten stellt es nicht ein.")}),
      search,
      ...(list.length ? [html("label", {className:"check"}, several(list, "all"), html("span", {textContent:words ? say("All found", "Všechny nalezené", "Alle gefundenen") : say("All routes", "Všechny cesty", "Alle Fahrstraßen")}), html("span", {className:"count", textContent:say(`${allowed} of ${all.length} allowed`, `povoleno ${allowed} z ${all.length}`, `${allowed} von ${all.length} zugelassen`)}))] : [])),
    ...[...groups].flatMap(([id, own]) => [
      html("h3", {}, html("label", {className:"check"}, several(own, `g${id}`), html("span", {textContent:`${own[0].key.from.signal ? say("Signal ", "Návěstidlo ", "Signal ") : ""}${startName(own[0])}`}))),
      html("ul", {}, ...own.map(row))]),
    ...(list.length ? [] : [html("p", {className:"empty", textContent:all.length ? say("Nothing found.", "Nic nenalezeno.", "Nichts gefunden.") : say("There are no routes on the plan.", "Na plánku nejsou žádné cesty.", "Im Gleisplan gibt es keine Fahrstraßen.")})]),
    ...(routeDraft ? [html("div", {className:"actions"}, html("button", {type:"button", textContent:say("Discard changes", "Zahodit změny", "Änderungen verwerfen"), onclick:() => { routeDraft = null; renderRouteTable(); }}),
      html("button", {type:"button", className:"primary", textContent:say("Save", "Uložit", "Speichern"), onclick:saveRouteTable}))] : []));
  box.scrollTop = top;
  const again = focused && [...box.querySelectorAll("[data-focus]")].find(e => e.dataset.focus === focused);
  if (again) { again.focus({preventScroll:true}); if (caret !== null) again.setSelectionRange(caret, caret); }
  previewRoute();
}
function showRouteTable(open) {
  routeTableOpen = open;
  if (!open) { routeDraft = shownRoute = null; routeFilter = ""; }
  if (open && legendOpen) showLegend(false);
  renderRouteTable();
}
/// Is there a route from the chosen start to the track that the user has refused?
const isRefused = section => refusedRoutes.some(r => r.shunting === shunts && !r.early && isFromStart(r) && sameSection(r.target, section));
$("#trainRoutes").onclick = () => showRouteTable(true);
$("#showLegend").addEventListener("click", () => { if (legendOpen && routeTableOpen) showRouteTable(false); });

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

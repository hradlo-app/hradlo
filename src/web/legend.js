"use strict";
// Legend: what the colors and marks of the plan mean, in a column beside it. The samples are drawn by
// the shapes and styles of the plan itself, so they are right in every look. It has only what
// can be seen on this plan.

let legendOpen = sessionStorage.getItem("legend") === "1";

/// A small piece of the plan: a horizontal track in the middle with the state `track`, `route` over it
/// and what `add` draws. `under` gets the layer below the track.
function legendSample({track = "free", route = null, held = "", siding = false, height = 26, add = () => {}, under = () => {}}) {
  const WIDTH = 66, y = 13, d = `M0 ${y}H${WIDTH}`, s = svg("svg", {class:"sample", viewBox:`0 0 ${WIDTH} ${height}`, width:WIDTH, height, "aria-hidden":true});
  if (track !== null) svg("path", {d, class:"bed"}, s);
  under(s);
  if (track !== null) svg("path", {d, class:siding ? "siding" : ""}, svg("g", {class:`block ${track}${route || held ? " reserved" : ""}`}, s));
  if (route) svg("path", {d, class:route}, svg("g", {class:"routes"}, s));
  add(s);
  return s;
}
/// The name of a train, the track is interrupted under it
const legendName = (name, kind) => legendSample({track:kind.split(" ")[0], route:kind.includes("held") ? "ready" : null, add:s => {
  const size = 15, w = nameWidth(name, size);
  svg("rect", {x:33 - w / 2, y:4, width:w, height:18, class:"backdrop"}, s);
  svg("text", {x:33, y:13, class:`train ${kind}`, style:`font-size:${size}px`}, s).textContent = name;
}});
function legendSwitch(position, kind = "") {
  const m = {x:26, y:13, right:true, down:true}, locked = kind === "locked", branch = [[26, 13], [36, 33], [66, 33]], p = {sections:[{lines:[branch]}]}, shapes = switchShapes(p, m);
  return legendSample({height:42, route:locked && position === "straight" ? "ready" : null, under:s => {
    const d = linesPath([branch]);
    svg("path", {d, class:"bed"}, s); svg("path", {d}, svg("g", {class:"block free"}, s));
  }, add:s => {
    svg("path", {d:shapes.mask, class:"mask"}, svg("g", {class:"switch"}, s));
    const g = svg("g", {class:`switch ${kind}`}, s), [active, idle] = shapes[position];
    svg("path", {d:idle, class:"idle"}, g); svg("path", {d:active, class:"active"}, g);
  }});
}
/// Like the signal `n` of the plan; `aspect` as in the state
const legendSignal = (n, aspect, kind = "") => legendSample({height:document.documentElement.dataset.look === "desk" ? 37 : 26, add:s => {
  const g = svg("g", {class:`${signalClass(n, aspect)} ${kind}`}, s), lit = deskLamps(n, aspect);
  for (const [color, e] of signalShapes({...n, x:42, y:13, left:false, name:""}, g)) e.setAttribute("class", `lamp ${color}${lit.includes(color) ? " lit" : ""}${aspect === "call_on" && color === "white" ? " flashing" : ""}`);
}});
const legendDistant = kind => legendSample({add:s => svg("path", {class:"mark", d:distantShape({x:33, y:13})}, svg("g", {class:`distant ${kind}`}, s))});
const legendArrow = (shape, kind) => legendSample({track:null, add:s => svg("path", {d:ARROW[shape]}, svg("g", {class:`arrow ${kind}`, transform:"translate(33 13)"}, s))});

/// Groups of [sample, text] for the present plan and look
function legendGroups() {
  const [desk, jop, estw, iecc] = ["desk", "jop", "estw", "iecc"].map(look => document.documentElement.dataset.look === look), colors = getComputedStyle($("#plan")), signals = drawnSignals(plan);
  const shunts = routes.some(r => r.shunting || plan.signals[r.signal].shunting), ownColor = colors.getPropertyValue("--shunt") !== colors.getPropertyValue("--route");
  const main = signals.filter(n => !n.shunting), departure = main.find(n => n.proceed.shunting), entry = main.find(n => !n.proceed.shunting);
  // the desk has lamps, the other looks only tell a stop from a permitted ride; a departure signal
  // has only two lamps, by which its other aspects look like "clear"
  const lamps = n => { const all = aspectsOf(plan, n), slow = all.find(id => /^\d+_clear$/.test(id)); return ["stop", "clear", ...(n === departure ? [] : [slow, "caution"]), "shunting", "call_on"].filter(id => all.includes(id)).map(id => [legendSignal(n, id), aspectName(n, id)]); };
  const some = (condition, rows) => condition ? rows() : [];
  return [
    [say("Tracks", "Koleje", "Gleise"), [
      [legendSample({}), say("Free track", "Volná kolej", "Freies Gleis")],
      [legendSample({track:"occupied"}), say("Occupied track", "Obsazená kolej", "Besetztes Gleis")],
      [legendSample({route:"ready"}), say("Set train route", "Postavená jízdní cesta", "Eingestellte Fahrstraße")],
      ...some(shunts && ownColor, () => [[legendSample({route:"ready shunt"}), say("Set shunting route", "Postavená posunová cesta", "Eingestellte Rangierfahrstraße")]]),
      [legendSample({route:"setting"}), say("Route being set or released", "Cesta se staví nebo ruší", "Fahrstraße wird eingestellt oder aufgelöst")],
      [legendSample({route:"broken"}), say("Route with a fault, or a sensor that loses contact", "Cesta s poruchou, nebo snímač, který ztrácí kontakt", "Gestörte Fahrstraße oder Melder mit Kontaktverlust")],
      // on the desk it is dark like a free track, and all tracks are dashed there
      ...some(!desk, () => [[legendSample({track:""}), say("The sensor has not reported yet", "Snímač se ještě neohlásil", "Der Melder hat sich noch nicht gemeldet")]]),
      ...some(estw && plan.sections.some(u => u.sensor === null), () => [[legendSample({track:"nosensor"}), say("Track without a sensor", "Kolej bez snímače", "Gleis ohne Melder")]]),
      ...some(!desk && plan.sections.some(u => isSiding(plan, u)), () => [[legendSample({siding:true}), say("Track only for shunting", "Kolej jen pro posun", "Gleis nur zum Rangieren")]]),
      ...some(routes.length, () => [[legendSample({under:s => svg("path", {d:"M0 13H66", class:"startline"}, s)}), say("Start of the route that you are choosing", "Začátek cesty, kterou právě volíte", "Start der Fahrstraße, die Sie gerade wählen")],
        [legendSample({add:s => svg("path", {d:"M0 13H66", class:"hit"}, svg("g", {class:"block target"}, s))}), say("Possible destination of this route", "Možný cíl této cesty", "Mögliches Ziel dieser Fahrstraße")]]),
      ...[[true, say("Closed track, or a switch closed in its position", "Výluka koleje, nebo výhybka uzavřená ve své poloze", "Gesperrtes Gleis oder in ihrer Stellung gesperrte Weiche")], [false, say("Note on a track or a switch", "Štítek na koleji nebo výhybce", "Hinweis an einem Gleis oder einer Weiche")]].map(([closed, words]) =>
        [jop || iecc && closed ? legendSample({under:s => svg("path", {d:"M0 13H66", class:`band${closed ? " closed" : ""}`}, s)}) : legendSample({add:s => { svg("rect", {x:23, y:4, width:20, height:18, class:"backdrop"}, s); markShape(33, 13, {closed}, s); }}), words])]],
    [say("Trains", "Vlaky", "Züge"), some(plan.locomotives.length, () => [
      [legendName("12", "occupied"), say("Train on the track", "Vlak na koleji", "Zug auf dem Gleis")],
      [legendName("12", "free held"), say("The train is going there", "Vlak tam teprve jede", "Der Zug fährt erst dorthin")],
      [legendName("12 ?", "occupied"), say("The place of the train is not certain", "Poloha vlaku není jistá", "Der Standort des Zuges ist nicht sicher")],
      [legendName("! 12", "occupied faulty"), say("Train with a fault", "Vlak s poruchou", "Zug mit einer Störung")]])],
    [say("Switches", "Výhybky", "Weichen"), some(plan.switches.length, () => [
      [legendSwitch("straight"), say("Straight", "Přímo", "Gerade")],
      [legendSwitch("branch"), say("Diverging", "Odbočkou", "Abzweigend")],
      [legendSwitch("unknown"), say("Unknown position", "Neznámá poloha", "Unbekannte Stellung")],
      [legendSwitch("straight", "locked"), say("Locked by a route", "Zamčená cestou", "Durch eine Fahrstraße verschlossen")],
      ...some(plan.switches.some(v => v.feedback), () => [[legendSwitch("straight", "failed"), say("It has not moved", "Nepřestavila se", "Sie hat sich nicht gestellt")]])])],
    [say("Signals", "Návěstidla", "Signale"), [
      ...some(!desk && main.length, () => [[legendSignal(main[0], "stop"), say("Stop", "Stůj", "Halt")], [legendSignal(main[0], "clear"), say("A ride is permitted", "Jízda je povolená", "Fahrt ist erlaubt")],
        ...some(iecc, () => [[legendSignal(main[0], "stop", "from"), say("Stop, but a route is set from the signal", "Stůj, ale od návěstidla je postavená cesta", "Halt, aber vom Signal ist eine Fahrstraße eingestellt")]]),
        ...[...(iecc ? ["caution"] : []), "shunting", "call_on"].flatMap(id => main.filter(n => aspectsOf(plan, n).includes(id)).slice(0, 1).map(n => [legendSignal(n, id), aspectName(n, id)]))]),
      ...some(desk && entry, () => lamps(entry)),
      ...some(desk && departure, () => lamps(departure).map(([sample, name]) => [sample, say(`Departure signal: ${inside(name)}`, `Odjezdové návěstidlo: ${inside(name)}`, `Ausfahrsignal: ${name}`)])),
      ...signals.filter(n => n.shunting).slice(0, 1).flatMap(n => ["stop", "shunting"].map(id => [legendSignal(n, id), aspectName(n, id)])),
      ...some((plan.distant_signals || []).length, () => [[legendDistant(""), say("Distant signal: caution", "Předvěst: výstraha", "Vorsignal: Halt erwarten")],
        [legendDistant("proceed"), say("Distant signal: another aspect", "Předvěst: jiná návěst", "Vorsignal: anderer Signalbegriff")]])]],
    // the desk does not show them
    [say("Beside the tracks", "Vedle kolejí", "Neben den Gleisen"), desk ? [] : [
      ...some((plan.arrows || []).length, () => [[legendArrow("set", "set"), say("Direction of the route set over the line", "Směr cesty postavené na trati", "Richtung der Fahrstraße auf der Strecke")],
        ...some(state && Object.keys(state.arrows).length, () => [[legendArrow("set", "open"), say("Direction for which the line is open", "Směr, pro který má trať souhlas", "Richtung, für die die Strecke die Erlaubnis hat")],
          ...(estw ? [[legendArrow("set", "busy"), say("A train is on this line", "Na této trati je vlak", "Auf dieser Strecke ist ein Zug")]] : []),
          [legendSample({track:null, add:s => [["7:29", "planned", 17], ["7:33", "late", 49]].forEach(([t, kind, x]) => svg("text", {x, y:13, class:`beside-arrow ${kind}`}, s).textContent = t)}), say("Planned departure of the train and its later real one", "Plánovaný odjezd vlaku a jeho pozdější skutečný", "Geplante Abfahrt des Zuges und seine spätere tatsächliche")]]),
        [legendArrow("idle", ""), say("No route is set over the line", "Na trati není postavená cesta", "Auf der Strecke ist keine Fahrstraße eingestellt")]]),
      ...some((plan.structures || []).some(t => !t.road), () => [[legendSample({track:null, add:s => svg("path", {d:"M8 13H58"}, svg("g", {class:"structure"}, s))}), say("Platform or bridge", "Nástupiště nebo most", "Bahnsteig oder Brücke")]]),
      ...some((plan.structures || []).some(t => t.road), () => [[legendSample({add:s => {
        const g = svg("g", {class:"structure road"}, s), road = [[[33, 0], [33, 26]]];
        svg("path", {d:linesPath(road), class:"dashes"}, g); svg("path", {d:roadPath(road)}, g);
      }}), say("Level crossing", "Přejezd", "Bahnübergang")]])]],
  ].filter(([, rows]) => rows.length);
}
function renderLegend() {
  const box = $("#legend"), button = $("#showLegend");
  box.hidden = !legendOpen;
  button.setAttribute("aria-expanded", legendOpen);
  document.body.classList.toggle("legended", legendOpen);
  if (!legendOpen || !plan) return box.replaceChildren();
  box.replaceChildren(html("div", {className:"top"}, html("h2", {textContent:say("Legend", "Legenda", "Legende")}), iconButton("close", say("Close", "Zavřít", "Schließen"), () => { showLegend(false); button.focus(); })),
    ...legendGroups().flatMap(([name, rows]) => [html("h3", {textContent:name}), html("ul", {}, ...rows.map(([sample, meaning]) => html("li", {}, sample, html("span", {textContent:meaning}))))]));
}
function showLegend(open) {
  legendOpen = open;
  sessionStorage.setItem("legend", open ? "1" : "0");
  renderLegend();
}
$("#showLegend").onclick = () => showLegend(!legendOpen);
// the look has been changed by its own handler before this one
$("#look").addEventListener("change", renderLegend);

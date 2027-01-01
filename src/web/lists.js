"use strict";
// Tabs next to the list of locomotives: switches, sensors, signals, lights and modules with their
// state and buttons. Lights and changeovers are only here, the others are on the plan too.

/// Until the command station says something, the state from the last time counts
const outputState = a => state.switches[a] ?? state.lastSwitches[a];
const lastKnown = a => state.switches[a] === undefined ? say(", the last known before closing", ", naposledy před vypnutím", ", zuletzt vor dem Beenden") : "";

function editOnPlan(list, i) {
  $("#edit").click();
  if (editor) editor.select(list, i);
}

/// Slopes of the connections between two tracks that a switch with more symbols makes: 1 = down
/// to the right, -1 = up to the right. Both of them are a scissors crossing.
const crossovers = v => new Set(v.symbols.flatMap(a => v.symbols.filter(b => !a.slanted && !b.slanted && a.right && !b.right && b.x > a.x && a.down !== b.down && (b.y > a.y) === a.down).map(() => a.down ? 1 : -1)));
/// What a picture of a switch consists of: lines to ride on when it is straight and when it
/// diverges, and the rest of the other ones, with a gap where they are cut off
function switchLines(v) {
  const slopes = [...crossovers(v)];
  if (slopes.length) {
    const wide = slopes.length > 1, from = wide ? 8 : 9, to = 26 - from, rail = y => [[1, y], [25, y]];
    // the ends of a slope: at the top and at the bottom for one down to the right
    const ends = s => s > 0 ? [3, 17] : [17, 3], cut = ([a, b], k) => [[from + (to - from) * k, a + (b - a) * k], [to - (to - from) * k, b - (b - a) * k]];
    return {straight:[rail(3), rail(17)], branch:slopes.map(ends).map(([a, b]) => [[1, a], [from, a], [to, b], [25, b]]),
      offBranch:slopes.map(s => cut(ends(s), wide ? .23 : .28)),
      offStraight:wide ? [] : ends(slopes[0]).map((y, i) => i ? [[1, y], [to - 5, y]] : [[from + 5, y], [25, y]])};
  }
  const {right, down, slanted} = v.symbols[0] || {right:true, down:false}, sx = right ? 1 : -1, sy = down ? 1 : -1;
  const [knee, points, ahead, branch] = (slanted ? [[0, 0], [-7, 8], [7, -8], [11, 0]] : [[-3, 0], [-11, 0], [11, 0], [7, 14]]).map(([x, y]) => [13 + x * sx, (slanted ? 10 : 10 - 7 * sy) + y * sy]);
  const off = leg => [[leg.map((c, i) => (c + knee[i]) / 2), leg]];
  return {straight:[[points, knee, ahead]], branch:[[points, knee, branch]], offStraight:off(ahead), offBranch:off(branch)};
}
/// Small picture of a switch lying as on the plan: a gap marks the leg to which it is not set.
/// `straight` undefined = the position is not known, all legs are then the same.
function switchPicture(v, straight, className = "") {
  const lines = switchLines(v), d = list => list.map(c => `M${c.map(k => k.join(" ")).join("L")}`).join("");
  const e = svg("svg", {viewBox:"0 0 26 20", width:26, height:20, class:`turnout ${className}`.trim(), "aria-hidden":true});
  svg("path", {d:straight === undefined ? d(lines.straight) + d(lines.branch) : d(straight ? lines.offBranch : lines.offStraight), class:"idle"}, e);
  if (straight !== undefined) svg("path", {d:d(straight ? lines.straight : lines.branch), class:"active"}, e);
  return e;
}

/// A bulb: white with rays when it is on, only its outline when it is off, dim when nobody knows
function bulbPicture(on) {
  const e = svg("svg", {viewBox:"0 0 24 24", width:22, height:22, class:`bulb${on === undefined ? " unknown" : on ? " lit" : ""}`, "aria-hidden":true});
  svg("path", {class:"glass", d:"M9.5 16.5c0-2-2.5-3-2.5-6.2a5 5 0 0 1 10 0c0 3.2-2.5 4.2-2.5 6.2Z"}, e);
  svg("path", {d:"M9.8 19h4.4M10.8 21.3h2.4"}, e);
  if (on) svg("path", {d:"M12 3V1.2M5.8 5.2L4.5 3.9M18.2 5.2L19.5 3.9M4 10.8H2.2M20 10.8H21.8"}, e);
  return e;
}

/// A changeover: a lever to one of two sides, in the middle when nobody knows
function changeoverPicture(on) {
  const e = svg("svg", {viewBox:"0 0 26 20", width:26, height:20, class:"module", "aria-hidden":true});
  svg("path", {d:`M4 4h3M4 16h3M22 10h-4L${on === undefined ? "9 10" : on ? "8 4" : "8 16"}`}, e);
  return e;
}

/// A board with terminals on both sides
function modulePicture() {
  const e = svg("svg", {viewBox:"0 0 26 20", width:26, height:20, class:"module", "aria-hidden":true});
  svg("path", {d:"M2.5 2.5h21v15h-21ZM6.5 2.5v4M11 2.5v4M15 2.5v4M19.5 2.5v4M6.5 17.5v-3M11 17.5v-3M15 17.5v-3M19.5 17.5v-3M9 9.5h8v2H9Z"}, e);
  return e;
}

/// Contacts of switches among the sensors
const contactRows = () => plan.switches.flatMap((v, i) => [["straight", say("straight", "přímo", "gerade")], ["diverging", say("diverging", "odbočkou", "abzweigend")]].filter(([k]) => v.feedback && v.feedback[k]).map(([k, side]) => ({
  number:v.feedback[k], name:`${v.name || say("Switch", "Výhybka", "Weiche")}, ${side}`, contact:true, buttons:[], edit:() => editOnPlan("switches", i),
  look:() => {
    const [active, flickers, changes] = state.sensors[v.feedback[k]] || [null, false, 0];
    return {lamp:flickers ? "warn" : active ? "lit" : "", words:(active === null ? say("unknown state", "neznámý stav", "unbekannter Zustand") : active ? say("contact on", "kontakt sepnutý", "Kontakt geschlossen") : say("contact off", "kontakt rozepnutý", "Kontakt offen")) + (flickers ? say(", flickers", ", kmitá", ", flackert") : ""),
      more:changes ? say(`changes: ${changes}`, `změny: ${changes}`, `Änderungen: ${changes}`) : ""};
  }})));

/// `rows` makes the rows from the plan. `look` of a row says what it shows now: its lamp,
/// words, the pressed button, and whether the buttons can not be used.
const LISTS = {
  switches:{
    empty:say("There are no switches on the plan.", "Na plánku nejsou žádné výhybky.", "Im Gleisplan sind keine Weichen."),
    rows:() => plan.switches.map((v, i) => ({
      number:v.address, shown:v.undriven ? "" : v.address, name:v.name || say("Switch", "Výhybka", "Weiche"), edit:() => editOnPlan("switches", i), mark:["switch", v.address],
      buttons:v.undriven ? [] : [[say("Straight", "Přímo", "Gerade"), () => command(`switch ${v.address} 1`)], [say("Diverging", "Odbočkou", "Abzweigend"), () => command(`switch ${v.address} 0`)],
        // to try in the simulator what happens then
        ...(state && state.simulator && v.feedback ? [[say("Fault", "Porucha", "Störung"), () => command(`sim-stick ${v.address}`)]] : [])],
      look:() => {
        const p = outputState(v.address), [, failed] = state.contacts[v.address] || [];
        if (failed) return {lamps:switchPicture(v, undefined, "failed"), words:say("has not moved", "nepřestavila se", "hat sich nicht gestellt")};
        if (p === undefined) return {lamps:switchPicture(v), words:say("unknown position", "neznámá poloha", "unbekannte Stellung"), more:v.undriven ? say("without a drive", "bez přestavníku", "ohne Antrieb") : ""};
        const locked = state.routes.some(l => routes[l.route] && routes[l.route].parts.some((part, k) => !l.released[k] && part.switches.some(s => s[0] === v.address)));
        return {lamps:switchPicture(v, p, locked ? "locked" : ""), words:(p ? say("straight", "přímo", "gerade") : say("diverging", "odbočkou", "abzweigend")) + lastKnown(v.address) + (locked ? say(", locked by a route", ", zamčená jízdní cestou", ", durch eine Fahrstraße verschlossen") : ""), more:v.undriven ? say("without a drive", "bez přestavníku", "ohne Antrieb") : "", pressed:p ? 0 : 1, held:locked};
      }}))},
  sensors:{
    empty:say("There are no sensors on the plan.", "Na plánku nejsou žádné snímače.", "Im Gleisplan sind keine Melder."),
    rows:() => [...new Set(plan.sections.map(u => u.sensor).filter(Boolean))].map(number => ({
      number, name:plan.sections.filter(u => u.sensor === number).map(u => u.name || say("Track", "Kolej", "Gleis")).join(", "), buttons:[],
      edit:() => editOnPlan("sections", plan.sections.findIndex(u => u.sensor === number)), mark:["section", plan.sections.findIndex(u => u.sensor === number)],
      look:() => {
        const delay = Math.max(...plan.sections.filter(u => u.sensor === number).map(u => u.free_delay || 0)).toLocaleString(LOCALE);
        const [occupied, flickers, changes, losses] = state.sensors[number] || [null, false, 0, 0];
        const words = occupied === null ? say("unknown state", "neznámý stav", "unbekannter Zustand") : occupied ? say("occupied", "obsazeno", "besetzt") : say("free", "volno", "frei");
        return {lamp:flickers ? "warn" : occupied ? "red" : "", words:words + (flickers ? say(", flickers", ", kmitá", ", flackert") : ""),
          more:[changes || losses ? say(`changes: ${changes}, short losses of contact: ${losses}`, `změny: ${changes}, krátké výpadky: ${losses}`, `Änderungen: ${changes}, kurze Kontaktverluste: ${losses}`) : "",
            delay !== "0" ? say(`free after ${delay} s`, `volno po ${delay} s`, `frei nach ${delay} s`) : ""].filter(Boolean).join(", ")};
      }})).concat(contactRows())},
  signals:{
    empty:say("There are no signals on the plan.", "Na plánku nejsou žádná návěstidla.", "Im Gleisplan sind keine Signale."),
    rows:() => drawnSignals(plan).map((n, i) => ({
      number:(outputsOf(n.stop)[0] || [""])[0], name:n.name, edit:() => editOnPlan("signals", i),
      buttons:[[say("Stop", "Stůj", "Halt"), () => command(`signal ${i} 0`)], [say("Allow a ride", "Povolit jízdu", "Fahrt erlauben"), () => command(`signal ${i} 1`)]], choice:aspectChoice(n, i),
      look:() => {
        const aspect = state.aspects[i], own = state.routes.filter(l => routes[l.route] && routes[l.route].signal === i);
        return {lamps:signalPicture(n, aspect), words:aspectName(n, aspect), more:n.stop ? "" : say("only on the plan, no address", "jen na plánku, nemá adresu", "nur im Gleisplan, keine Adresse"), pressed:aspect === undefined ? null : allows(aspect) ? 1 : 0, held:own.some(l => l.train !== null)};
      }})).concat((plan.distant_signals || []).map((d, i) => ({
      number:(outputsOf(Object.values(d.commands)[0])[0] || [""])[0], name:distantName(i), edit:() => editOnPlan("distant_signals", i), buttons:[],
      look:() => {
        const [aspect] = state.distant[i] || [], wired = Object.keys(d.commands).length > 0;
        return {lamps:signalPicture(d, aspect), words:aspectName(d, aspect), more:wired ? "" : say("only on the plan, no address", "jen na plánku, nemá adresu", "nur im Gleisplan, keine Adresse")};
      }})))},
  lights:{
    empty:say("There are no lights. \"Add\" makes a light or a changeover with two states from an output of an accessory module.", "Žádná světla tu nejsou. „Přidat“ založí na výstupu modulu příslušenství světlo nebo přepínač se dvěma stavy.", "Es gibt keine Lichter. „Hinzufügen“ macht aus einem Ausgang eines Zubehörmoduls ein Licht oder einen Umschalter mit zwei Stellungen."),
    rows:() => plan.lights.map(l => ({
      number:l.address, name:l.name, edit:() => editLight(l.address),
      buttons:[[stateOfChangeover(l.address, false) || say("Off", "Vypnout", "Aus"), () => command(`light ${l.address} 0`)], [stateOfChangeover(l.address, true) || say("On", "Zapnout", "Ein"), () => command(`light ${l.address} 1`)]],
      look:() => {
        const on = outputState(l.address);
        if (l.changeover) return {lamps:changeoverPicture(on), words:on === undefined ? say("unknown state", "neznámý stav", "unbekannter Zustand") : stateOfChangeover(l.address, on) + lastKnown(l.address), pressed:on === undefined ? null : on ? 1 : 0};
        const more = l.on === undefined ? "" : say(`by model time ${clockText(l.on)}–${clockText(l.off)}`, `podle času ${clockText(l.on)}–${clockText(l.off)}`, `nach Modellzeit ${clockText(l.on)}–${clockText(l.off)}`);
        if (on === undefined) return {lamps:bulbPicture(), words:say("unknown state", "neznámý stav", "unbekannter Zustand"), more};
        return {more, lamps:bulbPicture(on), words:(on ? say("on", "svítí", "ein") : say("off", "nesvítí", "aus")) + lastKnown(l.address), pressed:on ? 1 : 0};
      }}))}};

let shownList = "trains", listRows = [];
function showList(id) {
  shownList = id;
  for (const t of document.querySelectorAll(".locos [role=tab]")) t.setAttribute("aria-selected", t.id === `tab-${id}`);
  $("#trains").hidden = id !== "trains"; $("#list").hidden = id === "trains";
  $("#list").setAttribute("aria-labelledby", `tab-${id}`);
  $(".locos").classList.toggle("others", id !== "trains"); $("#addLight").hidden = id !== "lights"; $("#addModule").hidden = id !== "modules"; $("#addRule").hidden = id !== "rules";
  $("#list").scrollTop = 0;
  renderList();
  if (id !== "trains" && !calm.matches) $("#list").animate([{opacity:0}, {opacity:1}], {duration:160, easing:"ease-out"});
  if (state) refresh();
}
function renderList() {
  const list = LISTS[shownList];
  listRows = [];
  if (!list) return;
  // signals are found by their names, the others by numbers
  const order = shownList === "signals" ? (a, b) => a.name.localeCompare(b.name, LOCALE, {numeric:true}) : (a, b) => a.number - b.number;
  listRows = list.rows().sort(order).map(r => {
    r.lamp = html("td"); r.text = html("span"); r.more = html("span", {className:"quiet"});
    r.controls = r.buttons.map(([textContent, onclick]) => html("button", {type:"button", className:"ctl", textContent, onclick}));
    (r.choice || []).forEach(e => e.classList.add("ctl"));
    r.tr = html("tr", {ondblclick:e => { if (!e.target.closest("button,select")) r.edit(); }}, r.lamp, html("td", {className:"num", textContent:r.shown ?? r.number}),
      html("td", {className:"name"}, html("b", {textContent:r.name})), html("td", {className:"what"}, r.text, " ", r.more),
      html("td", {}, html("div", {className:"buttons"}, ...(r.choice || []), ...r.controls, ...(r.mark ? [iconButton("tag", say("Note or closure", "Štítek nebo uzavření", "Hinweis oder Sperre"), () => editMark(...r.mark))] : []), html("button", {type:"button", textContent:say("Edit", "Upravit", "Bearbeiten"), onclick:r.edit}))));
    return r;
  });
  $("#listRows").replaceChildren(...(listRows.length ? listRows.map(r => r.tr) : [html("tr", {}, html("td", {colSpan:5, className:"quiet", textContent:list.empty}))]));
}
function refreshList(alive) {
  for (const r of listRows) {
    const l = alive ? r.look() : {words:say("unknown state", "neznámý stav", "unbekannter Zustand")}, m = alive && r.mark && markOf(...r.mark);
    if (m) l.more = [l.more, markWords(m)].filter(Boolean).join(", ");
    const key = JSON.stringify([l.lamp, l.words, l.more]);
    if (r.key !== key) {
      r.key = key;
      r.lamp.replaceChildren(l.lamps || (l.lamp === undefined ? "" : html("span", {className:`led ${l.lamp}`})));
      r.text.textContent = l.words; r.more.textContent = l.more || "";
    }
    r.controls.forEach((b, i) => { setPressed(b, l.pressed === i); if (l.held) b.disabled = true; });
    if (l.held) (r.choice || []).forEach(e => e.disabled = true);
  }
}

/// Tracks chosen in a form, known by their sensors, each with a cross. `set` gets the changed list.
const trackRows = (p, sensors, set) => sensors.map(s => html("div", {className:"chosen-track"}, html("b", {textContent:p.sections.some(u => u.sensor === s) ? p.sections.find(u => u.sensor === s).name || namelessTrack(s) : missingTrack(s)}),
  iconButton("close", say("Remove the track", "Odebrat kolej", "Gleis entfernen"), () => set(sensors.filter(x => x !== s)))));
/// The other tracks of the plan
function trackSelect(p, without, take) {
  const all = [...new Map(p.sections.filter(u => u.sensor && !without.includes(u.sensor)).map(u => [u.sensor, u.name || namelessTrack(u.sensor)]))].sort((a, b) => a[1].localeCompare(b[1], LOCALE, {numeric:true}));
  const list = html("select", {ariaLabel:say("Add a track", "Přidat kolej", "Gleis hinzufügen"), onchange:() => take(+list.value)},
    html("option", {value:"", textContent:say("Add a track…", "Přidat kolej…", "Gleis hinzufügen…")}), ...all.map(([value, textContent]) => html("option", {value, textContent})));
  return list;
}

/// Adds (address null) or edits a light or a changeover
function editLight(address) {
  const v = plan.lights.find(l => l.address === address), o = $("#dialog");
  const [nameLabel, name] = field(say("Name", "Název", "Name"), v ? v.name : "", null, {maxLength:60, required:true});
  const [addressLabel, addr] = field(say("Address of the output (as of a switch)", "Adresa výstupu (jako u výhybky)", "Adresse des Ausgangs (wie bei einer Weiche)"), v ? address : freeAddress(plan, plan.lights.length ? plan.lights : plan.switches), null, {type:"number", min:1, max:2048, required:true});
  const inverted = html("input", {type:"checkbox", checked:!!v && v.inverted}), error = html("p", {className:"error"});
  const timed = html("input", {type:"checkbox", checked:!!v && v.on !== undefined, onchange:() => showTimes()});
  const [onLabel, on] = field(say("Turn on at", "Rozsvítit v", "Einschalten um"), clockValue(timed.checked ? v.on : 18 * 60), null, {type:"time"});
  const [offLabel, off] = field(say("Turn off at", "Zhasnout v", "Ausschalten um"), clockValue(timed.checked ? v.off : 6 * 60), null, {type:"time"});
  const c = v && v.changeover, NAMES = [say("Light", "Světlo", "Licht"), say("Changeover with two states", "Přepínač se dvěma stavy", "Umschalter mit zwei Stellungen")];
  const kind = html("select", {onchange:() => showTimes()}, ...NAMES.map(textContent => html("option", {textContent})));
  kind.selectedIndex = c ? 1 : 0;
  const [firstLabel, first] = field(say("Name of the first state (straight)", "Název prvního stavu (přímo)", "Name der ersten Stellung (gerade)"), c ? c.on : "", null, {maxLength:60});
  const [secondLabel, second] = field(say("Name of the second state (diverging)", "Název druhého stavu (odbočkou)", "Name der zweiten Stellung (abzweigend)"), c ? c.off : "", null, {maxLength:60});
  let guards = c ? c.sensors : [];
  const guardsLabel = html("div", {className:"tracks"}), showGuards = () => guardsLabel.replaceChildren(html("span", {textContent:say("Do not switch over when these tracks are occupied", "Nepřepínat, když jsou obsazené koleje", "Nicht umschalten, wenn diese Gleise besetzt sind")}),
    ...trackRows(plan, guards, s => { guards = s; showGuards(); }), trackSelect(plan, guards, s => { guards = [...guards, s]; showGuards(); }));
  showGuards();
  const timedLabel = html("label", {className:"inline"}, timed, say("By model time", "Podle modelového času", "Nach Modellzeit"));
  const showTimes = () => {
    const two = kind.selectedIndex === 1;
    timedLabel.hidden = two; firstLabel.hidden = secondLabel.hidden = guardsLabel.hidden = !two;
    onLabel.hidden = offLabel.hidden = two || !timed.checked; on.required = off.required = !two && timed.checked;
  };
  showTimes();
  const save = async onChange => {
    const p = JSON.parse(JSON.stringify(plan));
    onChange(p);
    const e = await savePlan(p);
    if (e) error.textContent = say("Not saved: ", "Neuloženo: ", "Nicht gespeichert: ") + e; else o.close();
  };
  o.replaceChildren(html("form", {onsubmit:e => {
    e.preventDefault();
    const n = {address:+addr.value, name:name.value.trim(), inverted:inverted.checked};
    if (kind.selectedIndex === 1) {
      n.changeover = {on:first.value.trim(), off:second.value.trim(), sensors:guards};
    } else if (timed.checked) { n.on = clockMinute(on.value); n.off = clockMinute(off.value); }
    save(p => { const i = p.lights.findIndex(l => l.address === address); if (i < 0) p.lights.push(n); else p.lights[i] = n; });
  }}, html("h3", {textContent:v ? say(`Edit: ${v.name}`, `Upravit: ${v.name}`, `Bearbeiten: ${v.name}`) : say("New light or changeover", "Nové světlo nebo přepínač", "Neues Licht oder neuer Umschalter")}), html("label", {}, say("Kind", "Druh", "Art"), kind), nameLabel, addressLabel, firstLabel, secondLabel, guardsLabel,
    html("label", {className:"inline"}, inverted, say("Wired the other way round (On turns it off)", "Obráceně zapojené (Zapnout ho zhasne)", "Umgekehrt verdrahtet (Ein schaltet aus)")),
    timedLabel, onLabel, offLabel,
    html("div", {className:"actions"}, error,
      ...(v ? [html("button", {type:"button", className:"danger", textContent:say("Delete", "Smazat", "Löschen"), onclick:() => save(p => { p.lights = p.lights.filter(l => l.address !== address); })})] : []),
      html("button", {type:"button", textContent:say("Cancel", "Zrušit", "Abbrechen"), onclick:() => o.close()}),
      html("button", {className:"primary", textContent:say("Save", "Uložit", "Speichern")}))));
  o.showModal();
}
for (const t of ["trains", ...Object.keys(LISTS)]) $(`#tab-${t}`).onclick = () => showList(t);
$("#addLight").onclick = () => editLight(null);

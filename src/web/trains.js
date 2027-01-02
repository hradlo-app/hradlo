"use strict";
// Automatic operation: list of trains, their names on the plan, editor of timetables.

const copy = x => JSON.parse(JSON.stringify(x));
const run = address => state && state.automation.trains.find(t => t.address === address);
const isAutomatic = address => { const r = run(address); return !!r && r.stage !== "parked" && r.stage !== "faulty"; };
/// Kinds of decoders with what is added to their numbers, see vehicle_address.rs
const PROTOCOLS = [["DCC", 0, 9983], ["Motorola", 10000, 255], ["mfx", 11000, 5000]];
const protocolOf = address => PROTOCOLS.findLast(p => address > p[1]) || PROTOCOLS[0];
const isDcc = address => protocolOf(address) === PROTOCOLS[0];
const shownAddress = address => isDcc(address) ? `${address}` : `${protocolOf(address)[0].replace("Motorola", "MM")} ${address - protocolOf(address)[1]}`;
const vehicle = address => plan.locomotives.find(l => l.address === address) || wagonOf(address);
const locoName = address => (vehicle(address) || {name:say(`Locomotive ${shownAddress(address)}`, `Lokomotiva ${shownAddress(address)}`, `Lok ${shownAddress(address)}`)}).name;
/// The locomotive to which this one is coupled, or null
const leaderOf = address => (plan.locomotives.find(l => (l.helpers || []).some(h => h.address === address)) || {address:null}).address;
const helpersOf = address => ((plan.locomotives.find(l => l.address === address) || {}).helpers || []).map(h => h.address);
/// Number of the train that the locomotive pulls, when it has one
const trainNumber = address => (plan.locomotives.find(l => l.address === address) || {}).train_number || "";
/// What stands in the track: the number of the train, otherwise the name of the locomotive
const trainLabel = address => trainNumber(address) || locoName(address);
const coupledNames = address => helpersOf(address).map(locoName);
const sectionWith = sensor => plan.sections.findIndex(u => u.sensor === sensor);
const namelessTrack = sensor => say(`track without a name (sensor ${sensor})`, `kolej bez názvu (snímač ${sensor})`, `Gleis ohne Namen (Melder ${sensor})`);
const missingTrack = sensor => say(`sensor ${sensor} (missing in the plan)`, `snímač ${sensor} (chybí v plánu)`, `Melder ${sensor} (fehlt im Gleisplan)`);
const trackName = sensor => {
  const u = plan.sections[sectionWith(sensor)];
  return u ? u.name || namelessTrack(sensor) : missingTrack(sensor);
};
let timetable = null;                                // open editor of a timetable
/// Where a locomotive is when automatic operation does not follow it: its sensor and whether that is sure
const knownPlace = address => { const p = state && state.whereabouts.find(p => p[0] === address); return p ? {sensor:p[1], sure:p[2]} : null; };
/// Name of the track or of the turntable with the sensor
const placeTitle = sensor => { const t = (plan.turntables || []).find(t => t.sensor === sensor); return t ? t.name : trackName(sensor); };
let trainRows = [], rowsKey = "", nameLayer = null, nameKey = null;

// --- list of locomotives, each of them once: driven by hand, by a timetable or sent somewhere
const route = t => t.stops.map(s => trackName(s.tracks[0].sensor)).filter((n, i, a) => n !== a[i - 1]).join(" → ");

/// Trains that run and are not among the locomotives, such as one deleted in the meantime
const extraTrains = () => state ? state.automation.trains.map(t => t.address).filter(a => !plan.locomotives.some(l => l.address === a) && !plan.trains.some(t => t.address === a)) : [];

const openFunctions = new Set();                     // addresses of trains whose functions are shown
function renderTrains() {
  const button = (textContent, title, onclick, className = "") => html("button", {textContent, title, onclick, className});
  const all = new Set([...plan.locomotives, ...plan.trains].map(l => l.address).concat(extraTrains()));
  rowsKey = String(extraTrains());
  trainRows = [...all].sort((a, b) => locoName(a).localeCompare(locoName(b), LOCALE)).map(a => {
    const loco = plan.locomotives.find(l => l.address === a), t = plan.trains.find(t => t.address === a) || {address:a};
    const r = {t, way:icon("way", "full way"), percent:html("span"), picture:html("img", {className:"loco", alt:"", hidden:true}), due:html("span", {className:"due", hidden:true, textContent:say("clean the wheels", "vyčistit kola", "Räder reinigen")}), text:html("span"), tune:html("span", {className:"tune", hidden:true})};
    r.speed = html("td", {className:"num"}, r.way, r.percent);
    r.drive = button("", "", () => {
      if (state.throttles.some(l => l.address === a)) return command(`release ${a}`);
      wanted = a;
      command(`acquire ${a}${[a, ...helpersOf(a)].some(x => state.foreign.includes(x)) ? " 1" : ""}`);
    }, "ctl");
    r.toggle = button(say("Start timetable", "Spustit řád", "Fahrplan starten"), "", () => command(`train ${a} ${r.on ? 0 : 1}`), "ctl");
    r.clear = button(say("Release sections", "Uvolnit úseky", "Abschnitte freigeben"), say("After you check the train or take it off the tracks, this releases its sections for others", "Až vlak zkontrolujete nebo sundáte z kolejí, uvolní jeho úseky pro ostatní", "Gibt die Abschnitte des Zuges für andere frei, nachdem Sie ihn geprüft oder vom Gleis genommen haben"), () => command(`train-clear ${a}`), "ctl danger");
    r.take = button(say("Take over", "Převzít", "Übernehmen"), say("Stops at once and goes under manual control", "Hned zastaví a přejde do ručního řízení", "Hält sofort an und geht in Handsteuerung über"), () => { wanted = a; command(`train-take ${a}`); }, "ctl");
    r.cancel = button(say("Cancel the ride", "Zrušit jízdu", "Fahrt abbrechen"), say("The train stays where it is", "Vlak zůstane stát, kde je", "Der Zug bleibt, wo er ist"), () => command(`train-take ${a}`), "ctl");
    r.send = button(say("Send…", "Poslat…", "Senden…"), "", () => openJourney(a));
    r.tune.append(say("it stopped ", "zastavil ", "hielt an: "), button(say("sooner", "dřív", "früher"), say("Next time it stops 0.5 s sooner", "Příště zastaví o 0,5 s dřív", "Nächstes Mal hält er 0,5 s früher an"), () => tuneStop(a, -.5)), button(say("later", "později", "später"), say("Next time it stops 0.5 s later", "Příště zastaví o 0,5 s později", "Nächstes Mal hält er 0,5 s später an"), () => tuneStop(a, .5)));
    r.functions = button(say("Functions", "Funkce", "Funktionen"), say("Lights, sounds and other functions, also during the ride", "Světla, zvuky a další funkce, i za jízdy", "Licht, Geräusche und andere Funktionen, auch während der Fahrt"), () => {
      if (!openFunctions.delete(a)) openFunctions.add(a);
      showFunctions(r);
    });
    // what is not needed every minute is under one button
    r.functions.className = "open-functions";
    r.place = loco && leaderOf(a) === null ? button(say("Where it stands…", "Kde stojí…", "Wo sie steht…"), say("Shows its name on the track that you click", "Ukáže její jméno na koleji, na kterou kliknete", "Zeigt ihren Namen auf dem angeklickten Gleis"), () => placing.begin(a), "open-place") : null;
    const others = [r.functions, ...(r.place ? [r.place] : []), button(say("Timetable", "Jízdní řád", "Fahrplan"), "", () => openTimetable(a), "open-timetable"), ...(loco ? [button(say("Speed and stopping", "Rychlost a zastavování", "Geschwindigkeit und Anhalten"), "", () => openSpeeds(a), "open-speeds"), button(say("Edit the locomotive", "Upravit lokomotivu", "Lok bearbeiten"), "", () => editLoco(a), "open-loco")] : [])];
    const open = button("", say("Other choices", "Další volby", "Weitere Optionen"), () => {
      const m = $("#rowMenu"), again = popup && popup.button === open;
      closePopup();
      if (again) return;
      m.replaceChildren(...others); openPopup(m, open);
    }, "open");
    open.append(icon("dots", "dots"));
    open.ariaLabel = `${say("Other choices", "Další volby", "Weitere Optionen")}: ${locoName(a)}`; open.setAttribute("aria-haspopup", "true"); open.setAttribute("aria-expanded", "false");
    const functions = html("div", {className:"fns"});
    r.f = functionButtons(functions, a, loco ? loco.functions : NO_FUNCTIONS, "ctl");
    r.more = html("tr", {className:"more", hidden:true}, html("td"), html("td", {colSpan:5}, functions));
    r.tr = html("tr", {ondblclick:e => { if (loco && !e.target.closest("button")) editLoco(a); }}, html("td", {}, r.picture), html("td", {className:"num", textContent:shownAddress(a)}),
      html("td", {className:"name", title:loco ? say("Double click: edit the locomotive", "Dvojklik: upravit lokomotivu", "Doppelklick: Lok bearbeiten") : ""}, html("b", {textContent:[locoName(a), ...coupledNames(a)].join(" + ")}), ...(trainNumber(a) ? [html("span", {className:"quiet number", title:say("Train number", "Číslo vlaku", "Zugnummer"), textContent:trainNumber(a)})] : []), r.due), r.speed,
      html("td", {className:"what", title:t.stops ? route(t) : ""}, r.text, r.tune),
      // these are always there and have their places, so that the same buttons are under each other
      html("td", {}, html("div", {className:"buttons"}, r.clear, r.cancel, html("span", {}, r.drive, r.take), html("span", {}, r.send), html("span", {className:"run"}, r.toggle), open)));
    return r;
  });
  if (popup && popup.menu === $("#rowMenu")) closePopup();
  $("#roster tbody").replaceChildren(...trainRows.flatMap(r => [r.tr, r.more]), ...renderWagons());
  nameKey = null;
}
/// Shows the row of a train that has just been sent somewhere
const showTrain = address => { const r = trainRows.find(r => r.t.address === address); if (r) r.tr.scrollIntoView({block:"nearest"}); };

/// Buttons of functions under a train that runs automatically
function showFunctions(r) {
  const l = (isAutomatic(r.t.address) || leaderOf(r.t.address) !== null) && state.throttles.find(l => l.address === r.t.address && l.owned);
  r.functions.hidden = !l;
  r.more.hidden = !l || !openFunctions.has(r.t.address);
  r.functions.setAttribute("aria-expanded", !r.more.hidden);
  if (l) r.f.forEach((f, i) => setPressed(f, !!(l.functions >> i & 1)));
}

// --- places of trains from before the program was closed
const offers = () => state ? state.positions.trains : [];
let placeView = null;                                // the open dialog: rows and a hint
function openPlaces() {
  const o = $("#dialog"), when = new Date(state.positions.time).toLocaleString(LOCALE, {day:"numeric", month:"numeric", hour:"numeric", minute:"2-digit"});
  const error = html("p", {className:"error"}), hint = html("p", {className:"error"});
  const rows = new Map(offers().map(p => [p.address, {check:html("input", {type:"checkbox"}), where:html("span", {className:"where"}), seen:null}]));
  placeView = {rows, hint};
  const forget = html("button", {type:"button", className:"danger", textContent:say("Forget", "Zapomenout", "Vergessen"), title:say("The trains then have to be driven to their home tracks by hand", "Vlaky je pak potřeba dovézt na výchozí koleje ručně", "Die Züge müssen dann von Hand auf ihre Heimatgleise gefahren werden"), onclick:async () => {
    if (!forget.dataset.sure) { forget.dataset.sure = 1; forget.textContent = say("Really forget?", "Opravdu zapomenout?", "Wirklich vergessen?"); return; }
    if (await command("forget-positions")) o.close();
  }});
  o.replaceChildren(html("form", {onsubmit:async e => {
    e.preventDefault();
    const chosen = [...rows].filter(([, r]) => r.check.checked).map(([a]) => a);
    if (!chosen.length) { error.textContent = say("Tick at least one train.", "Zaškrtněte aspoň jeden vlak.", "Haken Sie mindestens einen Zug an."); return; }
    // trains that have arrived just stand there
    const arrived = offers().every(p => p.parked || !chosen.includes(p.address));
    if (!await command(`restore ${chosen.join(" ")}`)) return;
    o.close();
    if (arrived) toast(say("The positions are confirmed.", "Polohy jsou potvrzené.", "Die Positionen sind bestätigt."));
    else toast(say("The trains will start when you press Continue above.", "Vlaky se rozjedou, až nahoře stisknete Pokračovat.", "Die Züge fahren los, wenn Sie oben auf Weiter drücken."));
  }}, html("h3", {textContent:say("Where the trains stand", "Kde stojí vlaky", "Wo die Züge stehen")}),
    html("p", {textContent:say(`State when Hradlo was closed: ${when}. Keep ticked only the trains that stand on these tracks. The switches under them must not have been moved since then.`, `Stav při vypnutí: ${when}. Nechte zaškrtnuté jen vlaky, které na těchto kolejích stojí. Výhybky pod nimi se od té doby nesměly přestavit.`, `Zustand beim Beenden von Hradlo: ${when}. Lassen Sie nur die Züge angehakt, die auf diesen Gleisen stehen. Die Weichen unter ihnen dürfen seitdem nicht gestellt worden sein.`)}),
    html("div", {className:"places"}, ...[...rows].map(([a, r]) => html("label", {}, r.check, html("b", {textContent:locoName(a)}), r.where))),
    hint, html("div", {className:"actions"}, error, forget,
      html("button", {type:"button", textContent:say("Later", "Později", "Später"), onclick:() => o.close()}), html("button", {className:"primary ctl", textContent:say("Confirm the positions", "Potvrdit polohy", "Positionen bestätigen")}))));
  refreshPlaces();
  o.showModal();
}
function refreshPlaces() {
  const all = offers();
  $("#placesBar").hidden = !all.length || state.control === "watch" || !!editor || !!timetable;
  text($("#placesBar span"), all.length === 1 ? say(`${locoName(all[0].address)} was not on its home track when Hradlo was closed.`, `${locoName(all[0].address)} při vypnutí nestál na výchozí koleji.`, `${locoName(all[0].address)} war beim Beenden von Hradlo nicht auf dem Heimatgleis.`) : say(`Trains not on their home tracks when Hradlo was closed: ${all.length}.`, `Vlaky, které při vypnutí nestály na výchozí koleji: ${all.length}.`, `Züge, die beim Beenden von Hradlo nicht auf ihrem Heimatgleis waren: ${all.length}.`));
  if (!placeView) return;
  text(placeView.hint, state.power === false ? say("The tracks have no power, so the sensors see nothing. Turn it on.", "Koleje nemají napájení, takže snímače nic nevidí. Zapněte ho.", "Die Gleise haben keine Spannung, deshalb sehen die Melder nichts. Schalten Sie sie ein.") : "");
  for (const p of all) {
    const r = placeView.rows.get(p.address), seen = !p.problem;
    if (!r) continue;
    // a sensor may answer a moment later
    if (r.seen !== seen) { r.seen = seen; r.check.checked = seen; r.check.disabled = !seen; }
    text(r.where, `${p.moving ? say("on the way, ", "na cestě, ", "unterwegs, ") : ""}${p.place}${seen ? "" : `: ${p.problem}`}`);
    r.where.className = seen ? "where" : "problem";
  }
}
$("#places").onclick = openPlaces;
$("#dialog").addEventListener("close", () => placeView = null);

/// The next stop at this track will be a bit sooner or later
async function tuneStop(address, by) {
  const r = run(address), p = copy(plan), t = p.trains.find(t => t.address === address);
  if (!r || r.stop === null) return;
  const sensor = plan.sections[r.section].sensor, track = t.stops[r.stop].tracks.find(k => k.sensor === sensor);
  if (!track) return;
  track.time = tenths(track.time + by);
  const drive = driveOf(address), from = (arrivals[address] || []).find(a => a[0] === r.stop && a[1] === sensor);
  for (const side of from ? from[2] : []) setStopTime(drive, sensor, side, track.time);
  putDrive(p, address, drive);
  const error = await savePlan(p);
  toast(error ? say("Not saved: ", "Neuloženo: ", "Nicht gespeichert: ") + error : say(`${locoName(address)}, ${trackName(sensor)}: stops ${track.time.toLocaleString(LOCALE)} s after entering.`, `${locoName(address)}, ${trackName(sensor)}: zastaví za ${track.time.toLocaleString(LOCALE)} s od vjezdu.`, `${locoName(address)}, ${trackName(sensor)}: hält ${track.time.toLocaleString(LOCALE)} s nach der Einfahrt an.`));
}
function refreshTrains(alive) {
  refreshPlaces();
  const {paused, trains} = state.automation, active = trains.filter(t => isAutomatic(t.address));
  $("#autoBar").hidden = !paused;
  text($("#autoBar span"), `${say("Automatic operation is paused", "Automatický provoz stojí", "Der Automatikbetrieb ist angehalten")}: ${paused}`);
  $("#pause").hidden = !!paused || !active.length;
  $("#allHome").hidden = !active.some(t => t.on);
  // the line with the last notice keeps a fault in sight, however many notices come after it
  const faulty = state.automation.trains.filter(t => t.stage === "faulty").map(t => locoName(t.address));
  text($("#fault"), faulty.length ? `${say("Fault", "Porucha", "Störung")}: ${faulty.join(", ")}` : "");
  $("#fault").hidden = !faulty.length;
  text($("#running"), active.length ? `${say("Automatic operation", "Automatický provoz", "Automatikbetrieb")}: ${active.length}` : "");
  if (rowsKey !== String(extraTrains())) renderTrains();
  for (const r of trainRows) {
    const a = r.t.address, s = run(a), home = r.t.stops ? r.t.stops[0].tracks[0].sensor : null, mistake = mistakes[a], journey = s && s.journey;
    const seen = (state.sensors[home] || [])[0] === true, active = isAutomatic(a), offer = !s && offers().find(p => p.address === a);
    const leader = leaderOf(a), where = knownPlace(a);
    const l = state.throttles.find(l => l.address === a), foreign = !l && [a, ...helpersOf(a)].some(x => state.foreign.includes(x)), manual = !!l && !active;
    const guest = home !== null && trains.find(t => t.address !== a && plan.sections[t.section] && plan.sections[t.section].sensor === home && t.ahead === null);
    r.on = active && s.on;
    r.tr.className = manual ? "own" : "";
    text(r.percent, l ? percent(l.speed) : "");
    r.way.toggleAttribute("hidden", !l); r.way.classList.toggle("reverse", !!l && !l.forward);
    r.speed.title = l ? realSpeed(a, l.speed) : "";
    showPicture(r.picture, a, "tank");
    text(r.text, capital(leader !== null ? say(`coupled to ${locoName(leader)}`, `přivěšená k ${locoName(leader)}`, `an ${locoName(leader)} gekuppelt`) : mistake && !journey ? say(`The timetable is not possible: ${mistake}`, `Jízdní řád nejde projet: ${mistake}`, `Der Fahrplan ist nicht möglich: ${mistake}`)
      : s && s.stage === "faulty" ? s.text
      : s && s.lost ? say(`${s.text}. The sensor does not see it, the track stays locked`, `${s.text}. Snímač ho nevidí, kolej zůstává zamčená`, `${s.text}. Der Melder sieht den Zug nicht, das Gleis bleibt verschlossen`)
      : offer ? say(`before closing: ${offer.place}, waits for you to confirm the position`, `před vypnutím: ${offer.place}, čeká na potvrzení polohy`, `vor dem Beenden: ${offer.place}, wartet auf Ihre Bestätigung der Position`)
      : active ? s.text + (s.delay ? `, ${say("delayed", "zpoždění", "verspätet")} ${s.delay} min` : "") + (s.on || journey ? "" : say(". It will go home and end", ". Dojede domů a skončí", ". Fährt nach Hause und endet"))
      : manual ? say("manual control", "ruční řízení", "Handsteuerung")
      : foreign ? say("driven by another throttle", "řídí ji jiný ovladač", "von einem anderen Fahrregler gesteuert")
      : journey ? s.text
      : home === null ? where ? where.sure ? say(`stands, ${placeTitle(where.sensor)}`, `stojí, ${placeTitle(where.sensor)}`, `steht, ${placeTitle(where.sensor)}`) : say(`perhaps ${placeTitle(where.sensor)}`, `možná ${placeTitle(where.sensor)}`, `vielleicht ${placeTitle(where.sensor)}`) : ""
      : guest ? say(`${locoName(guest.address)} stands on the home track ${trackName(home)}`, `na výchozí koleji ${trackName(home)} stojí ${locoName(guest.address)}`, `${locoName(guest.address)} steht auf dem Heimatgleis ${trackName(home)}`)
      : seen ? say(`ready, ${trackName(home)}`, `připravený, ${trackName(home)}`, `bereit, ${trackName(home)}`) : say(`the home track ${trackName(home)} is empty`, `výchozí kolej ${trackName(home)} je prázdná`, `das Heimatgleis ${trackName(home)} ist leer`)));
    r.text.className = leader !== null ? "quiet" : mistake && !journey || s && (s.stage === "faulty" || s.lost) ? "error" : active ? "" : "quiet";
    r.tune.hidden = !(s && s.stop !== null && s.stage === "standing");
    r.clear.hidden = !(s && (s.stage === "faulty" || s.stage === "parked" && (s.lost || journey)));
    r.clear.classList.toggle("danger", !journey || !!s && (s.stage === "faulty" || s.lost));
    r.take.hidden = !active || journey === "start";
    r.cancel.hidden = journey !== "start";
    r.drive.hidden = active;
    text(r.drive, l ? say("Release", "Pustit", "Abgeben") : foreign ? say("Take over", "Převzít", "Übernehmen") : say("Control", "Řídit", "Steuern"));
    r.drive.title = l ? say("Stop it and give up control", "Zastavit a přestat řídit", "Anhalten und die Steuerung abgeben") : "";
    // a button that can not be used now stays in its place, only gray and with the reason
    const allowed = !r.drive.disabled, faulty = !!s && s.stage === "faulty";
    const why = leader !== null ? say("It goes with the locomotive to which it is coupled", "Jede s lokomotivou, ke které je přivěšená", "Sie fährt mit der Lok, an die sie gekuppelt ist") : faulty ? say("First release the sections of the train", "Nejdřív uvolněte úseky vlaku", "Geben Sie zuerst die Abschnitte des Zuges frei") : active && journey ? say("The train is on its way to the chosen track", "Vlak jede na vybranou kolej", "Der Zug ist unterwegs zum gewählten Gleis") : "";
    const noToggle = why || (r.t.stops ? "" : say("The locomotive has no timetable", "Lokomotiva nemá jízdní řád", "Die Lok hat keinen Fahrplan"));
    const noSend = why || (active ? say("The train runs by its timetable", "Vlak jezdí podle jízdního řádu", "Der Zug fährt nach seinem Fahrplan") : "");
    if (leader !== null) { r.drive.disabled = true; r.drive.title = why; text(r.drive, say("Control", "Řídit", "Steuern")); }
    r.toggle.disabled = !allowed || !!noToggle; r.toggle.title = noToggle;
    r.send.disabled = !!noSend; r.send.title = noSend || say("Goes once to the track you choose", "Jednou dojede na kolej, kterou vyberete", "Fährt einmal auf das gewählte Gleis");
    text(r.toggle, r.on ? say("End timetable", "Ukončit řád", "Fahrplan beenden") : say("Start timetable", "Spustit řád", "Fahrplan starten"));
    showFunctions(r);
    // automatic operation keeps the places of its trains by itself
    if (r.place) r.place.hidden = !alive || active || !!offer || !!s && s.stage !== "faulty" && s.section !== null || state.control === "watch";
  }
  refreshWagons();
  placing.refresh(alive);
  showNames(alive);
}

// --- names of trains on the plan
/// Places for a name in the track: at its number, then the free pieces between signals and
/// switches from the longest. Each has its middle, the room there and the number before the name.
function namePlaces(u, i) {
  const number = labelViews.find(l => l.section === i);
  const at = number && [+number.e.getAttribute("x"), +number.e.getAttribute("y")];
  const symbols = [...drawnSignals(plan), ...(plan.distant_signals || []), ...plan.switches.flatMap(v => v.symbols)];
  const pieces = [];
  let first = at && [...at, 60, number.e.textContent + " "];
  for (const c of u.lines) c.slice(1).forEach((b, k) => {
    const a = c[k], y = a[1];
    if (y !== b[1]) return pieces.push([(a[0] + b[0]) / 2, (y + b[1]) / 2, Math.hypot(b[0] - a[0], b[1] - y) * .3, ""]);
    const from = Math.min(a[0], b[0]), to = Math.max(a[0], b[0]);
    const stops = [from, ...symbols.filter(n => Math.abs(n.y - y) < 3 && n.x > from && n.x < to).map(n => n.x).sort((a, b) => a - b), to];
    stops.slice(1).forEach((right, j) => {
      const left = stops[j];
      if (at && Math.abs(at[1] - y) < 6 && at[0] > left && at[0] < right) first = [...at, 2 * Math.min(at[0] - left, right - at[0]) - 18, number.e.textContent + " "];
      else pieces.push([(left + right) / 2, y, right - left - 18, ""]);
    });
  });
  return [...(first ? [first] : []), ...pieces.sort((a, b) => b[2] - a[2])];
}
const SMALLEST = 11;   // letters that can still be read
const nameWidth = (text, size) => (text.length + .7) * size * .6;
const overlap = (a, b) => a[0] < b[2] && b[0] < a[2] && a[1] < b[3] && b[1] < a[3];
/// Finds a place where the name covers no other one, no signal and no switch: in the track, or
/// beside it when it is too short. A name that is not needed (`must`) is left out instead.
function placeName(i, name, must, taken) {
  const places = namePlaces(plan.sections[i], i), box = (x, y, w) => [x - w / 2, y - 8, x + w / 2, y + 8];
  const free = b => !taken.some(o => overlap(b, o));
  for (const [x, y, room, number] of places) {
    const text = number + name, size = Math.min(17, room / nameWidth(text, 1));
    if (size >= SMALLEST && free(box(x, y, nameWidth(text, size)))) return {x, y, text, size};
  }
  if (!must || !places.length) return null;
  const w = nameWidth(name, SMALLEST), size = SMALLEST, [left, top, wide, high] = bounds(plan, 26);
  const seen = b => b[0] >= left && b[1] >= top && b[2] <= left + wide && b[3] <= top + high;
  const boxes = what => [...canvas.querySelectorAll(what)].map(e => { const b = e.getBBox(); return [b.x, b.y, b.x + b.width, b.y + b.height]; });
  const things = boxes("[data-list=signals],[data-list=distant_signals],[data-list=switches],[data-list=labels],[data-list=turntables]"), structures = boxes("[data-list=structures]"), arrows = [...canvas.querySelectorAll("[data-list=arrows]")].map(e => { const m = e.transform.baseVal.consolidate().matrix; return [m.e - 13, m.f - 13, m.e + 13, m.f + 13]; });
  const points = Array.from({length:Math.ceil(w / 8) + 1}, (_, k) => Math.min(k * 8, w) - w / 2);
  const spots = places.flatMap(([x, y]) => [0, -20, 20, -40, 40, -60, 60].flatMap(dx => [-17, 17, -25, 25].map(dy => [x + dx, y + dy, Math.abs(dx) + Math.abs(dy)])))
    .sort((a, b) => a[2] - b[2])
    .filter(([x, y]) => {
      const b = box(x, y, w);
      return seen(b) && free(b) && !things.some(o => overlap(b, o)) && !plan.sections.some(u => points.some(dx => distance([x + dx, y], u) < 10));
    });
  // over a platform only when there is no other place
  const spot = spots.find(([x, y]) => ![...structures, ...arrows].some(o => overlap(box(x, y, w), o))) || spots[0];
  // a train has to be seen even where there is no free place
  return spot ? {x:spot[0], y:spot[1], text:name, size} : {x:places[0][0], y:places[0][1], text:places[0][3] + name, size};
}
function showNames(alive) {
  const names = [], next = [], tables = [];   // where trains are, and where they are going
  if (alive && !editor && (!timetable || timetable.live)) {
    const {trains} = state.automation, busy = new Set();
    for (const t of trains) {
      // a train with a fault may have been driven away by hand
      if (t.section === null || t.stage === "faulty" && knownPlace(t.address)) continue;
      busy.add(t.section);
      const name = trainLabel(t.address);
      names.push([t.section, t.stage === "faulty" ? `! ${name}` : t.lost ? `${name} ?` : name, t.stage]);
      if (t.ahead !== null) next.push([t.ahead, name, ""]);
    }
    for (const p of offers()) {
      if (p.section === null || busy.has(p.section)) continue;
      busy.add(p.section);
      names.push([p.section, `${trainLabel(p.address)} ?`, ""]);
    }
    // driven by hand, or not started yet
    for (const [address, sensor, sure] of state.whereabouts) {
      const i = sectionWith(sensor), fault = (run(address) || {}).stage === "faulty", name = `${fault ? "! " : ""}${trainLabel(address)}${sure ? "" : " ?"}`;
      if (i >= 0) names.push([i, name, fault ? "faulty" : ""]); else tables.push([sensor, name]);
    }
  }
  const list = [...names, ...next].map(([i, name, kind], k) => [i, name, `train${sectionStates[i]}${heldSections.get(i) || ""} ${kind}`, k < names.length]);
  // trains at the arrows of lines with a consent, with the planned departure and the real one
  const leaving = alive && !editor && !hidesTraffic() ? Object.entries(state.arrows).filter(([, a]) => a[3]).map(([i, a]) => [+i, trainLabel(a[3][0]), a[3][1], a[3][2]]) : [];
  // signals of the relay desk take more room
  const key = JSON.stringify([document.documentElement.dataset.look, list, tables, markBoxes, leaving]);
  if (key === nameKey) return;
  nameKey = key;
  // the track is interrupted under the name
  const taken = [...markBoxes];
  nameLayer.replaceChildren(...list.flatMap(([i, name, kind, must]) => {
    const place = placeName(i, name, must, taken);
    if (!place) return [];
    const {x, y, text, size} = place, w = nameWidth(text, size);
    taken.push([x - w / 2, y - 9, x + w / 2, y + 9]);
    const e = svg("text", {x, y, class:kind, style:`font-size:${size}px`});
    e.textContent = text;
    return [svg("rect", {x:x - w / 2, y:y - 9, width:w, height:18, class:"backdrop"}), e];
  }), ...tables.flatMap(([sensor, name], k) => {
    // in the middle of the table, or under it when it is too small
    const t = (plan.turntables || []).find(t => t.sensor === sensor), w = nameWidth(name, 13), before = tables.slice(0, k).filter(o => o[0] === sensor).length;
    if (!t) return [];
    const y = w <= 2 * t.radius - 8 ? t.y + 18 * before : t.y + (isTraverser(t) ? t.travel + 10 : t.radius) + 14 + 18 * before;
    const e = svg("text", {x:t.x, y, class:"train occupied", style:"font-size:13px"});
    e.textContent = name;
    return [svg("rect", {x:t.x - w / 2, y:y - 9, width:w, height:18, class:"backdrop"}), e];
  }), ...(document.documentElement.dataset.look === "desk" ? [] : leaving).map(l => besideArrow(l, taken)));
}
/// The train that uses a line beside its arrow, where it covers the least
function besideArrow([i, name, planned, real], taken) {
  const m = canvas.querySelector(`[data-list=arrows][data-i="${i}"]`).transform.baseVal.consolidate().matrix, x = m.e, y = m.f;
  const words = [[name, ""], ...(planned === null ? [] : [[clockText(planned), real !== null && real !== planned ? "planned" : ""]]), ...(real === null || real === planned ? [] : [[clockText(real), real > planned ? "late" : ""]])];
  const w = nameWidth(words.map(t => t[0]).join(" "), SMALLEST), box = ([x, y]) => [x - w / 2, y - 7, x + w / 2, y + 7];
  const things = [...canvas.querySelectorAll("[data-list=signals],[data-list=distant_signals],[data-list=switches],[data-list=labels],[data-list=structures],[data-list=turntables]")].map(e => { const b = e.getBBox(); return [b.x, b.y, b.x + b.width, b.y + b.height]; });
  const covers = b => [...things, ...taken].filter(o => overlap(b, o)).length + plan.sections.filter(u => [0, .25, .5, .75, 1].some(k => distance([b[0] + k * w, (b[1] + b[3]) / 2], u) < 8)).length;
  const spots = [[x + 18 + w / 2, y], [x - 18 - w / 2, y], [x, y - 15], [x, y + 15]].map(s => [s, covers(box(s))]);
  const [spot] = spots.reduce((a, b) => b[1] < a[1] ? b : a);
  taken.push(box(spot));
  const e = svg("text", {x:spot[0], y:spot[1], class:"beside-arrow"});
  words.forEach(([t, kind], k) => svg("tspan", {class:kind}, e).textContent = (k ? " " : "") + t);
  return e;
}

// --- the user says where a locomotive stands: a click on its track
const placing = {
  address:null,
  begin(address) { closePopup(); selectStart(null); this.address = address; $("#routebar").dataset.key = ""; refresh(); },
  end() { this.address = null; $("#routebar").dataset.key = ""; refresh(); },
  async put(sensor) {
    if (sensor === null || sensor === undefined) return toast(say("This track has no sensor.", "Tahle kolej nemá snímač.", "Dieses Gleis hat keinen Melder."));
    if (await command(`stands ${this.address} ${sensor}`)) this.end();
  },
  /// It has the place of the bar for routes
  refresh(alive) {
    if (this.address === null) return;
    if (!alive || editor || timetable || !plan.locomotives.some(l => l.address === this.address)) return void (this.address = null);
    const bar = $("#routebar"), p = knownPlace(this.address), key = JSON.stringify(["place", this.address, p]);
    bar.hidden = false;
    if (bar.dataset.key === key) return;
    bar.dataset.key = key;
    const button = (textContent, onclick) => html("button", {textContent, onclick});
    bar.replaceChildren(html("b", {textContent:locoName(this.address)}),
      html("span", {textContent:say("click the track where it stands", "klikněte na kolej, kde stojí", "klicken Sie auf das Gleis, auf dem sie steht")}),
      ...(p && !p.sure ? [button(say(`Yes, ${placeTitle(p.sensor)}`, `Ano, ${placeTitle(p.sensor)}`, `Ja, ${placeTitle(p.sensor)}`), () => this.put(p.sensor))] : []),
      ...(p ? [button(say("Not on the layout", "Není na kolejišti", "Nicht auf der Anlage"), () => this.put(0))] : []),
      button(say("Cancel", "Zrušit", "Abbrechen"), () => this.end()));
  }
};

// --- editor of a timetable
const PERIODS = [15, 20, 30, 60, 120, 240, 480, 1440];
/// Choice of the side to which a train leaves; empty until the user or the program knows it
const sideChoice = (label, side, onchange) => {
  const e = html("select", {ariaLabel:label, onchange:() => onchange(e.value)}, ...SIDES.map(([value, textContent]) => html("option", {value, textContent})));
  e.value = side;
  return e;
};
const SIDES = [["left", say("to the left", "doleva", "nach links")], ["right", say("to the right", "doprava", "nach rechts")]];

class Timetable {
  constructor(address) {
    start = startTrack = null;
    const t = plan.trains.find(t => t.address === address);
    this.old = t ? address : null;
    this.t = t ? copy(t) : {address, stops:[{tracks:[], departure:"left", wait:10}], forward:true,
      functions:[0], give_way:0, every:60};
    this.takeDrive();
    // stops where the user has not chosen the side: the program takes the shorter way
    this.open = new Set(this.t.stops.filter(s => !SIDES.some(([side]) => side === s.departure)));
    this.active = t ? null : 0;
    this.way = []; this.problem = null;
    document.body.classList.add("editing", "timetable");
    $("#properties").hidden = false;
    this.changed();
  }
  close() {
    timetable = null;
    hideRide();
    document.body.classList.remove("editing", "timetable");
    $("#properties").hidden = true;
    renderAll(); refresh();
  }
  /// Speeds and stopping times belong to the locomotive
  takeDrive() {
    this.drive = driveOf(this.t.address);
    this.edited = new Set();                         // tracks with a time from the user
    Object.assign(this.t, {station_speed:this.drive.station_speed, line_speed:this.drive.line_speed});
  }
  /// What the user has changed goes to the locomotive, the rest comes from it
  shareTimes(arrivals) {
    const all = arrivals.map(([stop, sensor, from]) => [this.t.stops[stop].tracks.find(k => k.sensor === sensor), from]);
    for (const [track, from] of all) if (this.edited.has(track)) for (const side of from) setStopTime(this.drive, track.sensor, side, track.time);
    this.edited.clear();
    for (const [track, from] of all) {
      const known = from.map(side => stopTime(this.drive, track.sensor, side)).filter(Boolean).map(s => s.time);
      if (known.length) track.time = Math.min(...known);
      const input = this.times.get(track);
      if (input && document.activeElement !== input) input.value = track.time;
    }
  }
  /// Any change: draw at once, then ask the program whether the way is possible
  async changed() {
    this.render();
    const asked = this.asked = {};
    const missing = this.t.stops.findIndex(s => !s.tracks.length);
    let problem = missing === 0 ? say("Click the home track on the plan.", "Klikněte v plánku na výchozí kolej.", "Klicken Sie im Gleisplan auf das Heimatgleis.") : missing > 0 ? say(`Choose a track for stop ${missing + 1}, or delete it.`, `Vyberte kolej pro zastávku ${missing + 1}, nebo ji smažte.`, `Wählen Sie ein Gleis für Halt ${missing + 1} oder löschen Sie ihn.`)
      : this.t.stops.length < 2 ? say("Add another stop and click its track.", "Přidejte další zastávku a klikněte na její kolej.", "Fügen Sie einen weiteren Halt hinzu und klicken Sie auf sein Gleis.") : null, way = [], round = null, arrivals = [];
    const waiting = !!problem;
    const check = async stops => {
      const o = await fetch("/check", {method:"POST", headers:{"X-Hradlo-Panel":"1"}, body:JSON.stringify({...this.t, stops})}), answer = await o.text();
      if (o.ok) ({sections:way, round, arrivals} = JSON.parse(answer)); else problem = capital(answer) + ".";
      return o.ok;
    };
    const {stops} = this.t, open = stops.filter(s => this.open.has(s));
    if (!problem) try {
      // the sides found are checked once more, because all tracks of a stop have to suit them
      if (await check(stops.map(s => open.includes(s) ? {...s, departure:"any"} : s)) && open.length && this.asked === asked && timetable === this) {
        let from = 0;
        for (const [route, stop] of round) {
          if (from !== null && open.includes(stops[from])) stops[from].departure = plan.signals[routes[route].signal].left ? "left" : "right";
          from = stop;
        }
        stops.forEach((s, k) => this.sides[k].value = s.departure);
        await check(stops);
      }
    } catch { problem = say("The program does not respond.", "Program neodpovídá.", "Das Programm antwortet nicht."); }
    if (this.asked !== asked || timetable !== this) return;
    this.problem = problem; this.way = way;
    if (!problem) this.shareTimes(arrivals);
    this.result.textContent = problem || say("The way is possible. It is highlighted on the plan.", "Trasa se dá projet. V plánku je zvýrazněná.", "Der Weg ist möglich. Er ist im Gleisplan hervorgehoben.");
    this.result.className = problem && !waiting ? "error" : "";
    this.saveButton.disabled = !!problem;
    showRide(round, this.t);
    refresh();
  }
  /// Click on a track of the plan
  pick(i) {
    const u = plan.sections[i];
    if (this.active === null) return toast(say("First choose the stop on the right whose tracks you want to change.", "Nejdřív vpravo vyberte zastávku, které chcete koleje změnit.", "Wählen Sie rechts zuerst den Halt, dessen Gleise Sie ändern wollen."));
    if (u.sensor === null) return toast(say("This track has no sensor, a train would not know where to stop.", "Tahle kolej nemá snímač, vlak by na ní nepoznal, kde zastavit.", "Dieses Gleis hat keinen Melder, ein Zug wüsste nicht, wo er anhalten soll."));
    const s = this.t.stops[this.active], known = s.tracks.findIndex(k => k.sensor === u.sensor);
    // the time that suits other trains; a shorter one is safer
    const times = plan.locomotives.flatMap(l => l.drive && l.drive.stops || []).filter(k => k.sensor === u.sensor).map(k => k.time);
    const track = {sensor:u.sensor, time:times.length ? Math.min(...times) : 3};
    if (this.active === 0) {
      s.tracks = [track];
      // the direction of the locomotive makes sense only with a definite side
      const left = routes.filter(r => sameSection(r.start, i)).map(r => plan.signals[r.signal].left);
      s.departure = left.length && !left.includes(true) ? "right" : "left";
      if (this.t.stops.length === 1) this.addStop();
    } else if (known >= 0) s.tracks.splice(known, 1);
    else s.tracks.push(track);
    this.changed();
  }
  addStop() {
    this.t.stops.push({tracks:[], departure:"", wait:10});
    this.open.add(this.t.stops[this.t.stops.length - 1]);
    this.active = this.t.stops.length - 1;
  }
  /// A time after the previous departure, or a while from now
  suggestedDeparture(k) {
    const before = this.t.stops.slice(0, k).filter(s => s.departs !== undefined).pop();
    const minute = before ? before.departs + 10 : Math.ceil((state.clock.minute + 5) / 5) * 5;
    return minute % (24 * 60);
  }
  sectionClass(i) {
    const sensor = plan.sections[i].sensor;
    if (sensor === null) return "";
    const at = this.t.stops.findIndex((s, k) => (this.active === null || k === this.active) && s.tracks.some(t => t.sensor === sensor));
    return at >= 0 ? " picked" : this.way.includes(i) ? " way" : "";
  }
  stopView(s, k) {
    const button = (textContent, title, onclick, className = "") => html("button", {type:"button", textContent, title, onclick, className});
    const number = (value, onChange, attrs) => html("input", {type:"number", value, min:0, step:.1, onchange:e => {
      const n = parseFloat(e.target.value.replace(",", "."));
      if (n >= 0) onChange(n);
      this.changed();
    }, ...attrs});
    const active = this.active === k, last = k === this.t.stops.length - 1;
    const box = html("div", {className:"stop" + (active ? " active" : "")},
      html("div", {className:"head"}, html("b", {textContent:k ? say(`Stop ${k + 1}`, `${k + 1}. zastávka`, `Halt ${k + 1}`) : say("Home track", "Výchozí kolej", "Heimatgleis")}),
        button(active ? say("Done", "Hotovo", "Fertig") : say("Change tracks", "Změnit koleje", "Gleise ändern"), say("Choose the tracks by clicks on the plan", "Koleje vyberete kliknutím v plánku", "Wählen Sie die Gleise mit Klicks im Gleisplan"), () => { this.active = active ? null : k; this.changed(); }, active ? "primary" : ""),
        ...(k ? [iconButton("close", say("Delete the stop", "Smazat zastávku", "Halt löschen"), () => { this.t.stops.splice(k, 1); this.active = null; this.changed(); })] : [])));
    if (active) box.append(html("p", {textContent:k ? say("Click the plan to add or remove tracks. The first one is preferred.", "Klikáním v plánku přidáte nebo odeberete koleje. První má přednost.", "Klicken Sie im Gleisplan, um Gleise hinzuzufügen oder zu entfernen. Das erste wird bevorzugt.") : say("Click the track on the plan where the train begins and ends.", "Klikněte v plánku na kolej, kde vlak začíná a končí.", "Klicken Sie im Gleisplan auf das Gleis, auf dem der Zug beginnt und endet.")}));
    s.tracks.forEach((t, i) => {
      const time = number(t.time, n => { t.time = tenths(n); this.edited.add(t); }, {max:300, ariaLabel:say(`Stops in, ${trackName(t.sensor)}`, `Zastaví za, ${trackName(t.sensor)}`, `Hält nach, ${trackName(t.sensor)}`)});
      this.times.set(t, time);
      box.append(html("div", {className:"track"},
      html("span", {textContent:trackName(t.sensor)}),
      ...(i ? [iconButton("up", say("Prefer", "Upřednostnit", "Bevorzugen"), () => { s.tracks.splice(i - 1, 0, ...s.tracks.splice(i, 1)); this.changed(); })] : []),
      html("label", {className:"inline", title:say("How long after entering the track the train should stand. It is stored with the locomotive", "Za jak dlouho od vjezdu na kolej má vlak stát. Ukládá se k lokomotivě", "Wie lange nach der Einfahrt ins Gleis der Zug stehen soll. Gespeichert wird es bei der Lok")}, say("stops in", "zastaví za", "hält nach"), time, "s")));
    });
    const side = this.sides[k] = sideChoice(say("Departure", "Odjezd", "Abfahrt"), s.departure, x => { s.departure = x; this.open.delete(s); this.changed(); });
    const timed = s.departs !== undefined;
    box.append(html("div", {className:"track"},
      html("label", {className:"inline", title:timed ? say("Even a delayed train stands this long", "Tak dlouho stojí i zpožděný vlak", "So lange steht auch ein verspäteter Zug") : say("Zero means shunting: it just stops and goes on at once", "Nula znamená posun: jen zastaví a hned jede dál", "Null bedeutet Rangieren: Der Zug hält nur an und fährt sofort weiter")}, timed ? say("waits at least", "čeká aspoň", "wartet mindestens") : say("waits", "čeká", "wartet"), number(s.wait, n => s.wait = Math.min(n, 3600), {step:1, ariaLabel:say("Waits", "Čeká", "Wartet")}), "s"),
      html("label", {className:"inline"}, last && k ? say("home", "domů", "nach Hause") : say("leaves", "odjede", "Abfahrt"), side)));
    box.append(html("div", {className:"track"},
      html("label", {className:"inline", title:say("The train waits for its time. A delayed one leaves at once", "Vlak počká na svůj čas. Když má zpoždění, odjede hned", "Der Zug wartet auf seine Zeit. Ein verspäteter fährt sofort ab")}, html("input", {type:"checkbox", checked:timed, onchange:e => {
        if (e.target.checked) s.departs = this.suggestedDeparture(k); else delete s.departs;
        this.changed();
      }}), say("Departure by the clock", "Odjezd podle hodin", "Abfahrt nach der Uhr")),
      ...(timed ? [html("input", {type:"time", required:true, value:clockValue(s.departs), ariaLabel:say("Time of departure", "Čas odjezdu", "Abfahrtszeit"), onchange:e => {
        const m = clockMinute(e.target.value);
        if (m !== null) s.departs = m;
        this.changed();
      }})] : [])));
    return box;
  }
  render() {
    const f = $("#properties"), t = this.t, scroll = f.scrollTop;
    f.onsubmit = e => { e.preventDefault(); this.save(); };
    const loco = plan.locomotives.find(l => l.address === t.address);
    const choices = plan.locomotives.filter(l => l.address === t.address || !plan.trains.some(x => x.address === l.address));
    this.result = html("p", {role:"status", textContent:say("Checking the way…", "Ověřuji trasu…", "Der Weg wird geprüft…")});
    this.saveButton = html("button", {className:"primary", textContent:say("Save", "Uložit", "Speichern"), disabled:true});
    this.sides = []; this.times = new Map();
    f.replaceChildren(
      html("h3", {textContent:this.old === null ? say("New timetable", "Nový jízdní řád", "Neuer Fahrplan") : say(`Timetable: ${loco.name}`, `Jízdní řád: ${loco.name}`, `Fahrplan: ${loco.name}`)}),
      ...(this.old === null ? [html("label", {}, say("Locomotive", "Lokomotiva", "Lok"), html("select", {onchange:e => { t.address = +e.target.value; this.takeDrive(); this.changed(); }},
        ...choices.map(l => html("option", {value:l.address, textContent:`${l.name} (${shownAddress(l.address)})`, selected:l.address === t.address}))))] : []),
      ...t.stops.map((s, k) => this.stopView(s, k)),
      html("button", {type:"button", textContent:say("Add a stop", "Přidat zastávku", "Halt hinzufügen"), onclick:() => { this.addStop(); this.changed(); }}),
      html("p", {textContent:say("From the last stop the train returns to its home track and goes again.", "Z poslední zastávky se vlak vrací na výchozí kolej a jede znovu.", "Vom letzten Halt kehrt der Zug auf sein Heimatgleis zurück und fährt erneut los.")}),
      ...(t.stops.some(s => s.departs !== undefined) ? [html("label", {title:say("The time 6:20 repeated every hour means 6:20, 7:20, 8:20 and so on", "Čas 6:20 opakovaný každou hodinu znamená 6:20, 7:20, 8:20 a tak dál", "Die Zeit 6:20 mit Wiederholung jede Stunde bedeutet 6:20, 7:20, 8:20 und so weiter")}, say("Departures by the clock repeat", "Odjezdy podle hodin se opakují", "Wiederholung der Abfahrten nach der Uhr"),
        html("select", {onchange:e => { t.every = +e.target.value; this.changed(); }}, ...[...new Set([...PERIODS, t.every])].sort((a, b) => a - b).map(m =>
          html("option", {value:m, textContent:periodText(m), selected:m === t.every}))))] : []),
      speedNote(t),
      html("label", {}, say("Leaves the home track with", "Z výchozí koleje vyjíždí", "Verlässt das Heimatgleis mit"), html("select", {onchange:e => { t.forward = e.target.value === "1"; this.changed(); }},
        html("option", {value:1, textContent:say("locomotive forward", "lokomotivou vpřed", "Lok vorwärts"), selected:t.forward}), html("option", {value:0, textContent:say("locomotive backward", "lokomotivou vzad", "Lok rückwärts"), selected:!t.forward}))),
      html("label", {title:say("The train leaves only after its way has been free for this long", "Vlak odjede, až když mu cesta zůstane volná takhle dlouho", "Der Zug fährt erst ab, wenn sein Weg so lange frei war")}, say("Lets other trains go first (s)", "Pouští ostatní vlaky před sebe (s)", "Lässt andere Züge vor (s)"),
        html("input", {type:"number", min:0, max:120, value:t.give_way, onchange:e => { t.give_way = Math.max(0, Math.min(120, Math.round(+e.target.value) || 0)); }})),
      functionChoice(loco.functions, t.functions, on => { t.functions = on; }),
      html("div", {className:"result"}, this.result, html("div", {className:"actions"},
        ...(this.old === null ? [] : [html("button", {type:"button", className:"danger", textContent:say("Delete", "Smazat", "Löschen"), onclick:e => {
          if (e.target.dataset.sure) this.store(p => p.trains = p.trains.filter(x => x.address !== this.old), say("The timetable is deleted.", "Jízdní řád je smazaný.", "Der Fahrplan ist gelöscht."));
          else { e.target.dataset.sure = 1; e.target.textContent = say("Really delete?", "Opravdu smazat?", "Wirklich löschen?"); }
        }})]),
        html("button", {type:"button", textContent:say("Cancel", "Zrušit", "Abbrechen"), onclick:() => this.close()}), this.saveButton)));
    f.scrollTop = scroll;
  }
  save() {
    if (this.problem) return;
    this.store(p => {
      const i = p.trains.findIndex(x => x.address === this.old);
      if (i < 0) p.trains.push(this.t); else p.trains[i] = this.t;
      putDrive(p, this.t.address, this.drive);
    }, say("The timetable is saved.", "Jízdní řád je uložený.", "Der Fahrplan ist gespeichert."));
  }
  async store(change, message) {
    const p = copy(plan);
    change(p);
    const error = await savePlan(p);
    if (error) return toast(say("Not saved: ", "Neuloženo: ", "Nicht gespeichert: ") + error);
    this.close();
    toast(message);
  }
}
function openTimetable(address) { timetable = new Timetable(address); refresh(); }

$("#pause").onclick = () => command("pause");
$("#resume").onclick = () => command("resume");
$("#allHome").onclick = () => command("trains-off");
addEventListener("keydown", e => { if (e.key === "Escape" && timetable) timetable.close(); });

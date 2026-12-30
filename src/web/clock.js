"use strict";
// Model time in the header, its settings, and the way to the departure board.

const pad = n => String(n).padStart(2, "0");
const clockText = m => `${Math.floor(m / 60)}:${pad(m % 60)}`;
const clockValue = m => `${pad(Math.floor(m / 60))}:${pad(m % 60)}`;      // for <input type=time>
const clockMinute = v => { const m = /^(\d{1,2}):(\d{2})/.exec(v); return m ? m[1] * 60 + +m[2] : null; };
const periodText = m => {
  if (m % 60) return say(`every ${m} minutes`, `každých ${m} minut`, `alle ${m} Minuten`);
  const h = m / 60;
  return h === 1 ? say("every hour", "každou hodinu", "jede Stunde") : h === 24 ? say("once a day", "jednou denně", "einmal am Tag") : h < 5 ? say(`every ${h} hours`, `každé ${h} hodiny`, `alle ${h} Stunden`) : say(`every ${h} hours`, `každých ${h} hodin`, `alle ${h} Stunden`);
};
const RATES = [1, 2, 5, 6, 8, 10];
let clockView = null;                                // the open dialog

/// Real duration of an hour of model time
function hourText(rate) {
  const minutes = 60 / rate;
  return `${say("An hour of model time takes", "Modelová hodina trvá", "Eine Stunde Modellzeit dauert")} ${minutes === 1 ? say("a minute", "minutu", "eine Minute") : `${minutes.toLocaleString(LOCALE, {maximumFractionDigits:1})} min`}.`;
}
function refreshClock() {
  const {minute, rate, running, held} = state.clock, button = $("#modelTime"), still = !running || held;
  button.hidden = false;
  text(button.querySelector("b"), clockText(minute));
  button.classList.toggle("still", still);
  button.title = still ? say("The model time is stopped", "Modelový čas stojí", "Die Modellzeit ist angehalten") : say(`The model time runs ${rate}× faster than the real one`, `Modelový čas běží ${rate}× rychleji než skutečný`, `Die Modellzeit läuft ${rate}× schneller als die echte`);
  if (!clockView) return;
  text(clockView.now, clockText(minute));
  text(clockView.why, !running ? say("Stopped. Trains wait for their departures.", "Stojí. Vlaky čekají na odjezd.", "Angehalten. Die Züge warten auf ihre Abfahrt.") : held ? say("Stopped while trains can not run.", "Stojí, dokud vlaky nemůžou jezdit.", "Angehalten, solange keine Züge fahren können.") : say("Running.", "Běží.", "Läuft."));
  text(clockView.toggle, running ? say("Stop the time", "Zastavit čas", "Zeit anhalten") : say("Start the time", "Spustit čas", "Zeit starten"));
  if (document.activeElement !== clockView.rate) clockView.rate.value = rate;
  text(clockView.hour, hourText(rate));
}
function openClock() {
  const o = $("#dialog"), {minute, rate} = state.clock;
  const view = {now:html("b", {className:"now"}), why:html("span"), hour:html("p"), toggle:html("button", {type:"button", onclick:() => command(`clock-run ${state.clock.running ? 0 : 1}`)}),
    rate:html("select", {onchange:e => command(`clock-rate ${e.target.value}`)}, ...[...new Set([...RATES, rate])].sort((a, b) => a - b).map(n => html("option", {value:n, textContent:n === 1 ? say("like the real one", "jako skutečný", "wie die echte") : say(`${n}× faster`, `${n}× rychleji`, `${n}× schneller`)})))};
  const time = html("input", {type:"time", required:true, value:clockValue(minute), ariaLabel:say("New model time", "Nový modelový čas", "Neue Modellzeit")});
  o.replaceChildren(html("form", {className:"clock", onsubmit:async e => {
    e.preventDefault();
    const m = clockMinute(time.value);
    if (m !== null && await command(`clock ${Math.floor(m / 60)} ${m % 60}`)) toast(say("The model time is set. Trains wait for the nearest departures, delays do not count.", "Modelový čas je nastavený. Vlaky čekají na nejbližší odjezdy, zpoždění se nepočítá.", "Die Modellzeit ist gestellt. Die Züge warten auf die nächsten Abfahrten, Verspätungen zählen nicht."));
  }}, html("h3", {textContent:say("Model time", "Modelový čas", "Modellzeit")}),
    html("div", {className:"between"}, html("span", {}, view.now, " ", view.why), view.toggle),
    html("label", {}, say("How fast it runs", "Jak rychle běží", "Wie schnell sie läuft"), view.rate), view.hour,
    html("label", {}, say("Set the time", "Nastavit čas", "Zeit stellen"), html("span", {className:"set"}, time, html("button", {textContent:say("Set", "Nastavit", "Stellen")}))),
    html("p", {textContent:say("Trains whose timetable has departures by the clock leave by this time, and lights with set times turn on and off.", "Podle tohoto času odjíždějí vlaky, které mají v jízdním řádu zaškrtnutý odjezd podle hodin, a svítí světla s nastavenými časy.", "Nach dieser Zeit fahren Züge ab, deren Fahrplan Abfahrten nach der Uhr hat, und Lichter mit eingestellten Zeiten gehen an und aus.")}),
    html("div", {className:"actions"}, html("button", {type:"button", textContent:say("Departure board", "Odjezdová tabule", "Abfahrtstafel"), onclick:() => { o.close(); openBoard(); }}),
      html("button", {type:"button", className:"primary", textContent:say("Close", "Zavřít", "Schließen"), onclick:() => o.close()}))));
  clockView = view;
  refreshClock();
  o.showModal();
}
/// The application opens its own window, a browser another tab
function openBoard() {
  if (window.ipc && window.hasBoard) window.ipc.postMessage("board");
  else open("/board", "hradlo-board");
}
// --- the board next to the throttles; the choice is remembered as "1.station", see TABS
const boardChoice = (document.cookie.match(/(?:^|; )departures=([012])\.([^;]*)/) || []).slice(1);
let boardStation = decodeURIComponent(boardChoice[1] || ""), boardText = null;
const TABS = ["cards", "departures", "stations"];
function showTab(shown) {
  for (const t of TABS) { $(`#${t}`).hidden = t !== shown; $(`#tab-${t}`).setAttribute("aria-selected", t === shown); }
  document.cookie = `departures=${TABS.indexOf(shown)}.${encodeURIComponent(boardStation)}; path=/; max-age=31536000; SameSite=Strict`;
  if (shown === "departures") loadDepartures();
}
async function loadDepartures() {
  if ($("#departures").hidden) return;
  let answer = "";
  try { const o = await fetch("/departures"); if (o.ok) answer = await o.text(); } catch { /* an old board must not look like a valid one */ }
  if (answer !== boardText) { boardText = answer; drawDepartures(); }
}
/// In the look of the window with the board, see board.html
function drawDepartures() {
  const box = $("#departures"), empty = textContent => [html("p", {textContent})];
  const {clock, stations, rows} = boardText ? JSON.parse(boardText) : {stations:[], rows:[]};
  stations.sort((a, b) => a.localeCompare(b, LOCALE));
  const station = stations.includes(boardStation) ? boardStation : stations[0], here = rows.filter(r => r.station === station).slice(0, 12), still = clock && (!clock.running || clock.held);
  // a list that is just open must not close under the hand
  let choice = box.querySelector("select");
  if (!choice || [...choice.options].map(o => o.value).join("\n") !== stations.join("\n")) {
    choice = html("select", {ariaLabel:say("Station", "Stanice", "Bahnhof"), hidden:!stations.length, onchange:e => { boardStation = e.target.value; showTab("departures"); drawDepartures(); }}, ...stations.map(s => html("option", {textContent:s, value:s})));
    box.replaceChildren(html("header", {}, html("b", {textContent:say("Departures", "Odjezdy", "Abfahrt")}), choice, html("time"), iconButton("window", say("Open in its own window", "Otevřít v samostatném okně", "In eigenem Fenster öffnen"), openBoard)), html("div"));
  }
  if (station) choice.value = station;
  const time = box.querySelector("time"), [, body] = box.children;
  time.textContent = clock ? clockText(clock.minute) : ""; time.className = still ? "still" : "";
  time.title = still ? say("The model time is stopped", "Modelový čas stojí", "Die Modellzeit ist angehalten") : say("Model time", "Modelový čas", "Modellzeit");
  const about = d => [d.soon && say("It leaves soon", "Brzy odjede", "Fährt gleich ab"), d.here && say("The train is already on the track", "Vlak už stojí na koleji", "Der Zug steht bereits auf dem Gleis"), d.about && say("The time is estimated from the last ride", "Čas je odhad podle poslední jízdy", "Die Zeit ist nach der letzten Fahrt geschätzt"),
    d.via.length && `${say("Via", "Přes", "Über")} ${d.via.join(", ")}`].filter(Boolean).join(". ");
  const cell = (textContent, className) => html("td", {textContent, className});
  // all rows blink together, also after they are drawn again
  const beat = `--beat:-${Date.now() % 1000}ms`;
  const line = d => html("tr", {className:`${d.about ? "guess" : ""} ${d.soon ? "soon" : ""}`, style:beat, title:about(d)}, cell(clockText(d.time), "time"), cell(d.train, "train"), cell(d.to, "to"), cell(d.via.join(", "), "via"), html("td", {className:"track"}, html("span", {textContent:d.track || "", className:d.here ? "here" : ""})), cell(d.delay ? `${d.delay} min` : "", "delay"));
  const head = [[say("Time", "Čas", "Zeit"), "time"], [say("Train", "Vlak", "Zug"), "train"], [say("To", "Cíl", "Nach"), "to"], [say("Via", "Přes", "Über"), "via"], [say("Track", "Kolej", "Gleis"), "track"], [say("Delay", "Zpoždění", "Verspätung"), "delay"]];
  body.replaceChildren(...(here.length ? [html("table", {}, html("thead", {}, html("tr", {}, ...head.map(([textContent, className]) => html("th", {textContent, className})))), html("tbody", {}, ...here.map(line)))]
    : empty(!boardText ? say("The departures are not known.", "Odjezdy nejsou známé.", "Die Abfahrten sind nicht bekannt.")
      : !stations.length ? say("No train runs by the clock yet. In its timetable tick \"Departure by the clock\" at a stop.", "Žádný vlak zatím nejezdí podle hodin. V jeho jízdním řádu zaškrtněte u zastávky „Odjezd podle hodin“.", "Noch kein Zug fährt nach der Uhr. Haken Sie in seinem Fahrplan bei einem Halt „Abfahrt nach der Uhr“ an.")
      : say("No departures. Only trains with the automatic operation turned on are shown.", "Žádné odjezdy. Zobrazují se jen vlaky se zapnutým automatickým provozem.", "Keine Abfahrten. Angezeigt werden nur Züge mit eingeschaltetem Automatikbetrieb."))));
}
$("#tab-cards").onclick = () => showTab("cards");
$("#tab-departures").onclick = () => showTab("departures");
if (+boardChoice[0]) showTab(TABS[boardChoice[0]]);
setInterval(loadDepartures, 1000);

$("#modelTime").onclick = openClock;
$("#dialog").addEventListener("close", () => clockView = null);

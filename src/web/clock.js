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
const RATES = [1, 2, 5, 10, 15, 20, 30, 60];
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
$("#modelTime").onclick = openClock;
$("#dialog").addEventListener("close", () => clockView = null);

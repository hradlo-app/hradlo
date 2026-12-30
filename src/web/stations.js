"use strict";
// Local operation of a station, the third tab next to the throttles: the user is its dispatcher,
// answers to trains that other stations offer and offers trains to them. Routes are set on the plan, as on the JOP.

const stationChoice = (document.cookie.match(/(?:^|; )station=([^;]*)/) || [])[1];
let chosenStation = decodeURIComponent(stationChoice || ""), stationKey = null;
/// Trains that wait for an answer of the user, as "station.address"
const offersNow = () => state.stations.flatMap((s, i) => s.trains.filter(t => t.kind === "offered").map(t => `${i}.${t.address}`));
/// Is the train in a station whose routes the user sets?
const setByUser = address => state.stations.some(s => s.trains.some(t => t.address === address && (t.kind === "here" || t.kind === "coming")));

const STATION_BUTTONS = {
  accept:[say("Accept", "Přijmout", "Annehmen"), a => `consent ${a} 1`],
  refuse:[say("Refuse", "Odmítnout", "Ablehnen"), a => `consent ${a} 0`],
  offer:[say("Offer", "Nabídnout", "Anbieten"), a => `offer ${a} 1`],
  withdraw:[say("Withdraw", "Stáhnout nabídku", "Zurückziehen"), a => `offer ${a} 0`],
};

/// The departure from the timetable, `~` marks an estimate as on the departure board
function departureText(d) {
  if (!d) return "";
  const time = (d.about ? "~" : "") + clockText(d.time);
  return say(`departs ${time}`, `odjezd ${time}`, `Abfahrt ${time}`) + (d.delay ? `, +${d.delay} min` : "");
}
/// The times change often, so they are written into the rows that are there: a button must not be
/// replaced under the hand.
function drawDepartureTimes(trains) {
  document.querySelectorAll("#stations td.departs").forEach((cell, i) => {
    const d = trains[i].departs;
    text(cell, departureText(d));
    cell.title = !d ? "" : [d.about && say("The time is estimated from the last ride", "Čas je odhad podle poslední jízdy", "Die Zeit ist nach der letzten Fahrt geschätzt"), d.delay && say(`Delay ${d.delay} min`, `Zpoždění ${d.delay} min`, `Verspätung ${d.delay} min`)].filter(Boolean).join(". ");
  });
}

/// What the user can set on the plan now, by the timetable
const wayText = ways => `${say("Set the route", "Postavte cestu", "Fahrstraße einstellen")}: ${ways.join(say(" or ", " nebo ", " oder "))}`;

function refreshStations(allowed) {
  const all = state.stations, tab = $("#tab-stations"), offers = offersNow().length, name = say("Stations", "Stanice", "Bahnhöfe");
  tab.hidden = !all.length;
  text(tab, offers ? `${name} (${offers})` : name);
  if (!all.length && !$("#stations").hidden) showTab("cards");
  if ($("#stations").hidden) return;
  const index = Math.max(0, all.findIndex(s => s.name === chosenStation)), station = all[index];
  // a list that is just open must not close under the hand, so it is drawn only after a change
  const key = JSON.stringify([index, allowed, {...station, trains:station.trains.map(t => ({...t, departs:null}))}, all.map(s => [s.name, s.local, s.trains.filter(t => t.kind === "offered").length]), station.trains.map(t => trainLabel(t.address))]);
  if (key === stationKey) { drawDepartureTimes(station.trains); return; }
  stationKey = key;
  const button = (textContent, act) => html("button", {type:"button", textContent, className:"ctl", disabled:!allowed, onclick:act});
  const about = s => { const waits = s.trains.filter(t => t.kind === "offered").length; return s.name + (s.local ? say(", local", ", místní", ", örtlich") : "") + (waits ? ` (${waits})` : ""); };
  const choice = html("select", {ariaLabel:say("Station", "Stanice", "Bahnhof"), onchange:() => {
    chosenStation = all[choice.selectedIndex].name;
    document.cookie = `station=${encodeURIComponent(chosenStation)}; path=/; max-age=31536000; SameSite=Strict`;
    refreshStations(allowed);
  }}, ...all.map(s => html("option", {textContent:about(s)})));
  choice.selectedIndex = index;
  // trains from these stations are accepted without asking, as on a line with a given consent
  const from = station.local && station.from.length ? html("div", {className:"bar from"}, html("span", {}, say("Accept trains automatically from:", "Samočinně přijímat vlaky ze stanic:", "Züge selbsttätig annehmen aus:")),
    ...station.from.map(([i, name, on]) => html("label", {className:"inline"}, html("input", {type:"checkbox", checked:on, disabled:!allowed, onchange:async e => { const box = e.target; if (!await command(`accept-from ${index} ${i} ${box.checked ? 1 : 0}`)) box.checked = on; }}),
      name || (station.from.length > 1 ? say("others", "ostatní", "andere") : say("all", "všechny", "alle"))))) : "";
  const row = t => html("tr", {}, html("td", {}, html("b", {textContent:trainLabel(t.address)})), html("td", {className:"departs"}), html("td", {}, t.text, ...(t.ways.length ? [html("span", {className:"ways", textContent:wayText(t.ways)})] : [])),
    html("td", {className:"buttons"}, ...t.buttons.map(b => button(STATION_BUTTONS[b][0], () => command(STATION_BUTTONS[b][1](t.address))))));
  $("#stations").replaceChildren(
    html("div", {className:"bar"}, choice, html("span", {className:"buttons"}, button(station.local ? say("Give back", "Vrátit automatice", "Zurückgeben") : say("Local operation", "Převzít místní řízení", "Örtlich bedienen"), () => command(`station ${index} ${station.local ? 0 : 1}`)))), from,
    station.trains.length ? html("table", {}, html("tbody", {}, ...station.trains.map(row)))
      : html("p", {textContent:station.local ? say("No train is in the station or on the way to it.", "Ve stanici ani na cestě do ní není žádný vlak.", "Kein Zug steht im Bahnhof oder ist dorthin unterwegs.")
        : say("Hradlo sets the routes here.", "Cesty tady staví Hradlo.", "Hier stellt Hradlo die Fahrstraßen ein.")}));
  drawDepartureTimes(station.trains);
}
$("#tab-stations").onclick = () => { showTab("stations"); if (state) refresh(); };

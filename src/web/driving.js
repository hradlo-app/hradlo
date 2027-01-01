"use strict";
// Speeds and stopping times of a locomotive, a part of its form. Its timetable and its
// journeys take them from there, see driving.rs.

let arrivals = {}, sides = {};                       // from the program: sides from which trains come to their stops, and from which they can come to a track
const fromSide = side => side === "left" ? say("from the left", "zleva", "von links") : say("from the right", "zprava", "von rechts");
const inSeconds = n => `${n.toLocaleString(LOCALE)} s`;
/// A copy of them; the usual speeds for a locomotive without any
function driveOf(address) {
  const l = plan.locomotives.find(l => l.address === address);
  return {station_speed:40, line_speed:60, stops:[], ...copy(l && l.drive || {})};
}
const stopTime = (drive, sensor, from) => drive.stops.find(s => s.sensor === sensor && s.from === from);
/// The user has set the time, so there is no doubt about it any more
function setStopTime(drive, sensor, from, time) {
  const s = stopTime(drive, sensor, from);
  if (s) { s.time = time; delete s.other; } else drive.stops.push({sensor, from, time});
}
/// Puts them into a plan that is going to be saved
function putDrive(p, address, drive) {
  const l = p.locomotives.find(l => l.address === address);
  if (l) l.drive = drive;
}
const tenths = time => Math.min(300, Math.max(0, Math.round(time * 10) / 10));
/// The time in which the locomotive stops in the same place at another speed, as `time_at` in service.rs
function timeAt(address, time, before, now) {
  if (before === now) return time;
  const v = modelSpeed(address, before), w = modelSpeed(address, now), b = (recordOf(address) || {}).braking;
  if (v === null || w === null) return tenths(time * before / now);
  const rolls = speed => b ? b[1] * (speed / modelSpeed(address, b[0])) ** 2 : 0;
  return tenths((v * time + rolls(v) - rolls(w)) / w);
}

/// The speeds in a timetable and a journey, which only take them from the locomotive
const speedNote = t => html("p", {textContent:say(`Speed ${t.station_speed} % in stations and ${t.line_speed} % on the line, set in "Edit the locomotive".`, `Rychlost ${t.station_speed} % ve stanicích a ${t.line_speed} % na trati, nastavuje se v „Upravit lokomotivu“.`, `Geschwindigkeit ${t.station_speed} % in Bahnhöfen und ${t.line_speed} % auf der Strecke, eingestellt unter „Lok bearbeiten“.`)});

/// The part of the form. `get` returns the values, or undefined when nobody has set any.
function driveChoice(address) {
  const drive = driveOf(address), box = html("div", {className:"drive"}), list = html("div", {className:"stop-times"});
  let changed = plan.locomotives.some(l => l.address === address && l.drive);
  // every time belongs to a speed, so that going back to it loses nothing
  let times = drive.stops.filter(s => sectionWith(s.sensor) >= 0).map(s => ({...s, at:drive.station_speed}));
  const added = new Set(), shown = t => timeAt(address, t.time, t.at, drive.station_speed), find = (sensor, from) => times.find(t => t.sensor === sensor && t.from === from);
  const percent = (label, key) => {
    const output = html("output", {textContent:`${drive[key]} %`});
    return html("label", {className:"percent"}, html("span", {textContent:label}), html("input", {type:"range", min:5, max:100, step:5, value:drive[key],
      oninput:e => { drive[key] = +e.target.value; changed = true; output.textContent = `${drive[key]} %`; if (key === "station_speed") draw(); }}), output);
  };
  const set = (sensor, from, text) => {
    const time = parseFloat(text.replace(",", ".")), old = find(sensor, from);
    changed = true;
    if (text.trim() === "") { times = times.filter(t => t !== old); added.add(sensor); }
    else if (time >= 0 && time <= 300) {
      if (!old) times.push({sensor, from, time, at:drive.station_speed});
      else { Object.assign(old, {time, at:drive.station_speed}); delete old.other; }
    }
    draw();
  };
  const row = sensor => {
    const all = ["left", "right"].filter(from => (sides[sensor] || []).includes(from) || find(sensor, from));
    return [html("div", {className:"stop-time"}, html("span", {textContent:trackName(sensor)}), ...all.map(from => {
      const t = find(sensor, from);
      return html("label", {className:`inline ${from}`}, html("input", {type:"number", min:0, max:300, step:.1, value:t ? shown(t) : "", ariaLabel:`${trackName(sensor)}, ${fromSide(from)}`, onchange:e => set(sensor, from, e.target.value)}), "s");
    })), ...all.map(from => find(sensor, from)).filter(t => t && t.other !== undefined).map(t => html("div", {className:"doubt"},
      html("p", {textContent:say(`The timetable had two times ${fromSide(t.from)}: ${inSeconds(t.time)} and ${inSeconds(t.other)}.`, `V jízdním řádu byly ${fromSide(t.from)} dva časy: ${inSeconds(t.time)} a ${inSeconds(t.other)}.`, `Der Fahrplan hatte ${fromSide(t.from)} zwei Zeiten: ${inSeconds(t.time)} und ${inSeconds(t.other)}.`)}),
      ...[t.time, t.other].map(time => html("button", {type:"button", textContent:say(`Use ${inSeconds(time)}`, `Použít ${inSeconds(time)}`, `${inSeconds(time)} verwenden`), onclick:() => { changed = true; t.time = time; delete t.other; draw(); }}))))];
  };
  const draw = () => {
    const name = (a, b) => trackName(a).localeCompare(trackName(b), LOCALE, {numeric:true}), used = [...new Set([...times.map(t => t.sensor), ...added])].sort(name);
    const others = Object.keys(sides).map(Number).filter(s => !used.includes(s)).sort(name), old = times.find(t => t.at !== drive.station_speed), known = modelSpeed(address, drive.station_speed) !== null;
    const add = html("select", {ariaLabel:say("Add a track", "Přidat kolej", "Gleis hinzufügen"), onchange:() => { added.add(others[add.selectedIndex - 1]); draw(); }},
      html("option", {textContent:say("Add a track…", "Přidat kolej…", "Gleis hinzufügen…"), selected:true}), ...others.map(s => html("option", {textContent:trackName(s)})));
    list.replaceChildren(
      ...(old ? [html("div", {className:"doubt"}, html("p", {textContent:say(`The times are recalculated from ${old.at} % to ${drive.station_speed} %.`, `Časy jsou přepočítané z ${old.at} % na ${drive.station_speed} %.`, `Die Zeiten sind von ${old.at} % auf ${drive.station_speed} % umgerechnet.`)
        + (known ? "" : say(" The speed is not measured, so it is only an estimate.", " Rychlost není změřená, takže je to jen odhad.", " Die Geschwindigkeit ist nicht gemessen, daher ist es nur eine Schätzung."))}),
        html("button", {type:"button", textContent:say("Keep the original times", "Nechat původní časy", "Ursprüngliche Zeiten behalten"), onclick:() => { for (const t of times) t.at = drive.station_speed; draw(); }}))] : []),
      ...(used.length ? [html("div", {className:"stop-time sides"}, ...["left", "right"].map(side => html("span", {className:side}, icon("way"), fromSide(side))))] : []), ...used.flatMap(row), ...(others.length ? [add] : []));
  };
  box.append(html("h4", {textContent:say("Speed", "Rychlost", "Geschwindigkeit")}),
    percent(say("In stations and on switches", "Ve stanicích a na výhybkách", "In Bahnhöfen und auf Weichen"), "station_speed"), percent(say("On the line", "Na trati", "Auf der Strecke"), "line_speed"),
    html("h4", {textContent:say("Stopping times", "Časy zastavení", "Anhaltezeiten")}), html("p", {textContent:say("Seconds from entering the track until the train stands.", "Sekundy od vjezdu na kolej do zastavení vlaku.", "Sekunden von der Einfahrt ins Gleis bis zum Stillstand.")}), list);
  draw();
  return {box, get() {
    if (!changed) return undefined;
    const stops = times.map(({at, ...t}) => ({...t, time:timeAt(address, t.time, at, drive.station_speed), ...(t.other === undefined ? {} : {other:timeAt(address, t.other, at, drive.station_speed)})}));
    return {station_speed:drive.station_speed, line_speed:drive.line_speed, ...(stops.length ? {stops} : {})};
  }};
}

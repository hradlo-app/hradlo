"use strict";
// Aspects of signals: names, lamps, and the commands for them in the editor.

/// The order is that of the codes in the command "signal" and of `Aspect` in signals.rs
const ASPECTS = [
  ["stop", say("Stop", "Stůj", "Halt"), ["red"]],
  ["clear", say("Clear", "Volno", "Fahrt"), ["green"]],
  ["caution", say("Caution", "Výstraha", "Halt erwarten"), ["yellow"]],
  ["expect_40", say("Expect 40", "Očekávej 40", "40 erwarten"), ["yellow flashing"]],
  ["expect_60", say("Expect 60", "Očekávej 60", "60 erwarten"), ["yellow flashing fast"]],
  ["40_clear", say("Speed 40 and clear", "Rychlost 40 a volno", "Geschwindigkeit 40 und Fahrt"), ["green", "yellow"]],
  ["40_caution", say("Speed 40 and caution", "Rychlost 40 a výstraha", "Geschwindigkeit 40 und Halt erwarten"), ["yellow", "yellow"]],
  ["40_expect_40", say("Speed 40 and expect 40", "Rychlost 40 a očekávej 40", "Geschwindigkeit 40 und 40 erwarten"), ["yellow flashing", "yellow"]],
  ["40_expect_60", say("Speed 40 and expect 60", "Rychlost 40 a očekávej 60", "Geschwindigkeit 40 und 60 erwarten"), ["yellow flashing fast", "yellow"]],
  ["60_clear", say("Speed 60 and clear", "Rychlost 60 a volno", "Geschwindigkeit 60 und Fahrt"), ["green", "yellow", "stripe"]],
  ["60_caution", say("Speed 60 and caution", "Rychlost 60 a výstraha", "Geschwindigkeit 60 und Halt erwarten"), ["yellow", "yellow", "stripe"]],
  ["60_expect_40", say("Speed 60 and expect 40", "Rychlost 60 a očekávej 40", "Geschwindigkeit 60 und 40 erwarten"), ["yellow flashing", "yellow", "stripe"]],
  ["60_expect_60", say("Speed 60 and expect 60", "Rychlost 60 a očekávej 60", "Geschwindigkeit 60 und 60 erwarten"), ["yellow flashing fast", "yellow", "stripe"]],
  ["call_on", say("Call-on", "Přivolávací návěst", "Ersatzsignal"), ["red", "white flashing"]],
  ["shunting", say("Shunting permitted", "Posun dovolen", "Rangieren erlaubt"), ["white"]]];

const allows = aspect => aspect !== undefined && aspect !== "stop";
const aspectName = (n, aspect) => aspect === "stop" && n.shunting ? say("Shunting forbidden", "Posun zakázán", "Rangieren verboten")
  : (ASPECTS.find(a => a[0] === aspect) || [, say("Unknown aspect", "Neznámá návěst", "Unbekannter Signalbegriff")])[1];

/// Lamps of the signal from the top, as they shine on the real one
function lamps(n, aspect) {
  const colors = aspect === "stop" && n.shunting ? ["blue"] : (ASPECTS.find(a => a[0] === aspect) || [, , []])[2];
  return html("span", {className:"lamps", ariaHidden:"true"}, ...colors.map(c => html("i", {className:c})));
}

/// Choice of an aspect for a signal without a route. Those without a command are there
/// too, but can not be chosen: the signal has no output for them. A signal without an
/// address is only on the plan and can show anything.
function aspectChoice(n, i) {
  if (n.shunting) return [];
  const all = ASPECTS.map((a, code) => [a[0], code]).slice(1), can = id => !n.stop || !!n.proceed[id];
  const s = html("select", {ariaLabel:say("Another aspect", "Jiná návěst", "Anderer Signalbegriff")}, html("option", {value:"", textContent:say("Another aspect…", "Jiná návěst…", "Anderer Signalbegriff…")}),
    ...all.map(([id, code]) => html("option", {value:code, disabled:!can(id), textContent:aspectName(n, id) + (can(id) ? "" : say(" (no command)", " (nemá povel)", " (kein Befehl)"))})));
  s.onchange = () => { const code = s.value; s.value = ""; if (code) command(`signal ${i} ${code}`); };
  return [s];
}

/// Table of commands in the editor. `change` runs a change of the plan and redraws,
/// `reject` says what is wrong.
function aspectTable(n, change, reject) {
  const rows = ASPECTS.filter(([id]) => id === "stop" || (id === "shunting" || !n.shunting));
  const get = id => id === "stop" ? n.stop : n.proceed[id];
  const set = (id, c) => {
    if (id === "stop") n.stop = c; else if (c) n.proceed[id] = c; else delete n.proceed[id];
  };
  return html("table", {className:"aspects"}, html("tbody", {}, ...rows.map(([id]) => {
    const c = get(id), name = aspectName(n, id);
    const address = html("input", {value:c ? c[0] : "", inputMode:"numeric", autocomplete:"off", ariaLabel:`${name}: ${say("address", "adresa", "Adresse")}`});
    const position = html("select", {disabled:!c, ariaLabel:`${name}: ${say("position", "poloha", "Stellung")}`},
      html("option", {value:"1", textContent:say("straight", "přímo", "gerade")}), html("option", {value:"0", textContent:say("diverging", "odbočkou", "abzweigend")}));
    position.value = c && !c[1] ? "0" : "1";
    address.onchange = () => {
      const t = address.value.trim();
      if (t && !(/^\d+$/.test(t) && +t >= 1 && +t <= 2048)) return reject(say("The address of a signal is 1 to 2048.", "Adresa návěstidla je 1 až 2048.", "Die Adresse eines Signals ist 1 bis 2048."));
      change(() => {
        const first = id === "stop" && !n.stop && !Object.keys(n.proceed).length;
        set(id, t ? [+t, c ? c[1] : id !== "stop"] : null);
        // the simplest signal: one address, two positions
        if (first && t) set(n.shunting ? "shunting" : "clear", [+t, true]);
        if (id === "stop" && !t) n.proceed = {};
      });
    };
    position.onchange = () => change(() => set(id, [c[0], position.value === "1"]));
    return html("tr", {}, html("td", {}, lamps(n, id)), html("td", {textContent:name}), html("td", {}, address), html("td", {}, position));
  })));
}

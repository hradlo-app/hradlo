"use strict";
// Aspects of signals: signalling systems, names, and the commands for them in the editor; distant
// signals on the plan. Their pictures are in signal-pictures.js. The names of aspects are those of `Aspect::id` in signals.rs:
// a speed, "repeat" when the next signal is near, and what to expect there.

/// Signalling systems, as `Signalling` in signalling.rs. `limit` and `expect` make of a speed the one
/// that the system can show, 0 = it can not announce any. `others` are the aspects set by hand and
/// shunting. `parts` = a main and a distant signal on one mast have commands of their own.
/// `ride` = has it this one, when the speeds alone do not tell.
const nearestOf = (...speeds) => v => speeds.find(s => v >= s) || USUAL_SPEED, anySpeed = v => v;
const SIGNALLING = {
  czech:{name:say("ČSD, SŽ and ŽSR, since 1962", "ČSD, SŽ a ŽSR, od roku 1962", "ČSD, SŽ und ŽSR, seit 1962"), limit:anySpeed, expect:v => Math.max(v, USUAL_SPEED), repeats:true,
    others:["call_on", "train_allowed", "shunting"]},
  csd1954:{name:say("ČSD, 1954 to 1962", "ČSD, 1954 až 1962", "ČSD, 1954 bis 1962"), speeds:[80, 60, 40], limit:nearestOf(80, 60), expect:nearestOf(80, 60), repeats:true, others:["call_on", "shunting"],
    ride:({limit, next, repeats}) => !limit ? !repeats || next !== "clear" : (limit === 40 ? next === "caution" : next === "clear" && !repeats),
    code:(n, {limit, next, expect}) => limit ? next === "clear" ? say("passing over a diverging switch", "průjezd odbočkou", "Durchfahrt abzweigend") : say("entry over a diverging switch", "vjezd odbočkou", "Einfahrt abzweigend") : expect ? say("slow", "pomalu", "langsam") : ""},
  mechanical:{name:say("ČSD and SŽ, mechanical signals", "ČSD a SŽ, mechanická návěstidla", "ČSD und SŽ, Formsignale"), speeds:[40], limit:() => USUAL_SPEED, expect:() => 0, others:["call_on"]},
  hv:{name:say("DB, H/V signals", "DB, návěstidla H/V", "DB, H/V-Signale"), limit:anySpeed, expect:anySpeed, parts:true, others:["call_on", "on_sight", "shunting"],
    code:(n, a) => GERMAN[a.next] || [n.commands ? "" : !a.limit || a.limit >= 70 ? "Hp 1" : "Hp 2", a.limit && a.limit !== 40 ? "Zs 3" : "",
      ...(n.commands || n.announces ? [a.next === "caution" ? "Vr 0" : !a.expect || a.expect >= 70 ? "Vr 1" : "Vr 2", a.expect && a.expect !== 40 ? "Zs 3v" : ""] : [])].filter(Boolean).join(", ")},
  ks:{name:say("DB, Ks signals", "DB, návěstidla Ks", "DB, Ks-Signale"), limit:anySpeed, expect:anySpeed, others:["call_on", "on_sight", "shunting"],
    code:(n, a) => GERMAN[a.next] || [a.next === "caution" ? "Ks 2" : "Ks 1", a.expect ? "Zs 3v" : "", a.limit ? "Zs 3" : ""].filter(Boolean).join(", ")},
  hl:{name:say("DR, Hl signals", "DR, návěstidla Hl", "DR, Hl-Signale"), speeds:[100, 60, 40], limit:nearestOf(100, 60), expect:nearestOf(100), pair:true, others:["call_on", "on_sight", "shunting"],
    codes:{stop:"Hp 0", call_on:"Zs 1", on_sight:"Zs 7", shunting:"Ra 12",
      clear:["Hl 1", "Hl 2", "Hl 3b", "Hl 3a"], expect_100:["Hl 4", "Hl 5", "Hl 6b", "Hl 6a"], expect_40:["Hl 7", "Hl 8", "Hl 9b", "Hl 9a"], caution:["Hl 10", "Hl 11", "Hl 12b", "Hl 12a"]}},
  austrian:{name:say("ÖBB", "ÖBB", "ÖBB"), limit:anySpeed, expect:anySpeed, parts:true, others:["call_on", "on_sight", "shunting"]},
  polish:{name:say("PKP", "PKP", "PKP"), speeds:[100, 60, 40], limit:nearestOf(100, 60), expect:nearestOf(100), pair:true, others:["call_on", "shunting"],
    codes:{stop:"S1", call_on:"Sz", shunting:"Ms2",
      clear:["S2", "S6", "S10a", "S10"], expect_100:["S3", "S7", "S11a", "S11"], expect_40:["S4", "S8", "S12a", "S12"], caution:["S5", "S9", "S13a", "S13"]},
    distant:{caution:1, clear:2, expect_100:3, expect_40:4}}};
const GERMAN = {stop:"Hp 0", call_on:"Zs 1", on_sight:"Zs 7", shunting:"Sh 1"};
const signallingOf = p => SIGNALLING[p && p.signal_system || "czech"];
/// The one that counts now, also while the plan is being edited
const signalling = () => signallingOf(editor ? editor.p : plan);

const SPEEDS = Array.from({length:14}, (_, i) => 160 - 10 * i), USUAL_SPEED = 40;
const OTHER_ASPECTS = {
  stop:say("Stop", "Stůj", "Halt"),
  on_sight:say("Ride on sight", "Jízda podle rozhledových poměrů", "Fahrt auf Sicht"),
  call_on:say("Call-on", "Přivolávací návěst", "Ersatzsignal"),
  train_allowed:say("Train ride permitted", "Jízda vlaku dovolena", "Zugfahrt erlaubt"),
  shunting:say("Shunting permitted", "Posun dovolen", "Rangieren erlaubt")};

/// Parts of an aspect: the speed from this signal (0 = none), is a warning repeated, the speed to
/// expect, and the rest of the name
function aspectParts(id) {
  const [, limit, rest] = /^(?:(\d+)_)?(.*)$/.exec(id), repeats = rest.startsWith("repeat_"), next = repeats ? rest.slice(7) : rest;
  return {limit:+limit || 0, repeats, next, expect:next.startsWith("expect_") ? +next.slice(7) : 0};
}
const allows = aspect => aspect !== undefined && aspect !== "stop";
/// Classes of a signal on the plan
const signalClass = (n, aspect) => `signal${n.shunting ? " shunting" : ""}${allows(aspect) ? " proceed" : ""}${aspect === "call_on" ? " call-on" : aspect === "shunting" || n.shunting && allows(aspect) ? " shunts" : ["caution", "on_sight"].includes(aspectParts(aspect || "").next) ? " warns" : ""}`;
/// Without a distant signal on its mast the main one says nothing about the next one
const saysNoNext = n => !!signalling().parts && !n.commands && !n.shunting && !n.announces;
/// What the rule book calls the aspect
function aspectCode(n, id) {
  const system = signalling(), {codes, speeds} = system, a = aspectParts(id);
  if (system.code) return system.code(n, a);
  if (system.distant && n.commands) return (a.repeats ? "Sp" : "Os") + system.distant[a.next];
  if (system.distant && n.shunting && id === "stop") return "Ms1";
  const code = codes && codes[a.next];
  return Array.isArray(code) ? code[a.limit ? 1 + speeds.indexOf(a.limit) : 0] : code;
}
/// `short` = without the speed, where that has been said already
function aspectName(n, id, short) {
  if (id === undefined) return say("Unknown aspect", "Neznámá návěst", "Unbekannter Signalbegriff");
  const code = aspectCode(n, id);
  return aspectMeaning(n, id, short) + (code ? ` (${code.replace(/ (?=\d)/g, "\u00a0")})` : "");
}
function aspectMeaning(n, id, short) {
  if (id === "stop" && n.shunting) return say("Shunting forbidden", "Posun zakázán", "Rangieren verboten");
  const {limit, repeats, next, expect:v} = aspectParts(id), {pair} = signalling(), expect = v === 40 && pair ? say("40 or 60", "40 nebo 60", "40 oder 60") : v;
  if (limit && saysNoNext(n)) return say(`Speed ${limit}`, `Rychlost ${limit}`, `Geschwindigkeit ${limit}`);
  if (v && repeats && signalling() === SIGNALLING.austrian) return say("Repeated expect a lower speed", "Opakované očekávej nižší rychlost", "Geringere Geschwindigkeit erwarten wiederholt");
  const name = OTHER_ASPECTS[next] ? OTHER_ASPECTS[next]
    : next === "clear" ? repeats ? say("Repeated clear", "Opakované volno", "Fahrt wiederholt") : say("Clear", "Volno", "Fahrt")
    : next === "caution" ? repeats ? say("Repeated caution", "Opakovaná výstraha", "Halt erwarten wiederholt") : say("Caution", "Výstraha", "Halt erwarten")
    : repeats ? say(`Repeated expect ${expect}`, `Opakované očekávej ${expect}`, `${expect} erwarten wiederholt`) : say(`Expect ${expect}`, `Očekávej ${expect}`, `${expect} erwarten`);
  return limit && !short ? say(`Speed ${limit} and ${inside(name)}`, `Rychlost ${limit} a ${inside(name)}`, `Geschwindigkeit ${limit} und ${name}`) : name;
}
/// Has a main signal of the system such an aspect? Commands for the others stay in the plan until the
/// user returns to their system.
function hasAspect(p, id) {
  const system = signallingOf(p), a = aspectParts(id), {limit, repeats, next, expect} = a;
  if (id === "stop") return true;
  if (next === "on_sight" && system === SIGNALLING.czech) return true;
  if (OTHER_ASPECTS[next]) return system.others.includes(id);
  return !(repeats && !system.repeats) && (!limit || system.limit(limit) === limit) && (!expect || system.expect(expect) === expect) && (!system.ride || system.ride(a));
}
/// The same for a distant signal
const announces = (p, id) => { const {limit, repeats, next, expect} = aspectParts(id); return !limit && !OTHER_ASPECTS[next] && (!expect || nextSpeed(p, repeats)(expect) === expect); };
/// The Austrian repeating signal has one aspect for all speeds
const nextSpeed = (p, repeats) => repeats && signallingOf(p) === SIGNALLING.austrian ? () => USUAL_SPEED : signallingOf(p).expect;
/// Speeds that signals of the plan can say: those of its switches, and those with a command
const speedsOf = (p, commands) => {
  const system = signallingOf(p), said = Object.keys(commands).filter(id => hasAspect(p, id)).flatMap(id => { const {limit, expect} = aspectParts(id); return [limit, expect]; });
  const used = new Set([USUAL_SPEED, ...p.switches.map(v => system.limit(v.speed || USUAL_SPEED)), ...said]);
  return SPEEDS.filter(v => used.has(v));
};
/// Speeds to expect at the next signal
const expected = (p, speeds, repeats) => [...new Set(speeds.map(nextSpeed(p, repeats)))].filter(Boolean).map(v => `expect_${v}`);
/// Aspects a signal may need on this plan, in the order for lists. The Czech rule book has no
/// repeated warning for speeds over 40, and 30 is announced as 40.
function aspectsOf(p, n) {
  if (n.shunting) return ["stop", "shunting"];
  const system = signallingOf(p), commands = {...n.proceed, ...n.distant_commands}, speeds = speedsOf(p, commands), next = saysNoNext(n) ? ["clear"] : ["clear", ...expected(p, speeds), "caution"];
  const repeats = system.repeats && (n.near || Object.keys(commands).some(id => aspectParts(id).repeats)), czech = system === SIGNALLING.czech, sight = czech && !n.automatic;
  const from = v => {
    const before = v ? `${v}_` : "", slow = v <= USUAL_SPEED;
    return [...next.map(id => before + id), ...(repeats && slow ? next.slice(v === 30 ? -1 : 1).map(id => `${before}repeat_${id}`) : []), ...(sight && slow ? [`${before}on_sight`] : [])];
  };
  // one of an automatic block has no switches behind it and can not show the aspects set by hand
  const all = ["stop", ...(n.automatic ? [0] : [0, ...speeds]).flatMap(from), ...(n.automatic ? [] : system.others)].filter(id => hasAspect(p, id));
  return czech ? [...all, ...Object.keys(n.proceed).filter(id => !all.includes(id))] : all;
}
const distantAspects = (p, d) => ["caution", ...expected(p, speedsOf(p, d.commands), d.repeats).reverse(), "clear"].map(id => (d.repeats ? "repeat_" : "") + id);
/// Has the signal a command for the aspect? One in two parts needs only that of the main part.
const hasCommand = (n, id) => { const {limit, next} = aspectParts(id); return !!n.proceed[signalling().parts && !OTHER_ASPECTS[next] ? (limit ? `${limit}_` : "") + "clear" : id]; };

/// Choice of an aspect for a signal without a route. Those without a command are there
/// too, but can not be chosen: the signal has no output for them. A signal without an
/// address is only on the plan and can show anything.
function aspectChoice(n, i) {
  if (n.shunting || n.automatic) return [];
  const can = id => !n.stop || hasCommand(n, id);
  const s = html("select", {ariaLabel:say("Another aspect", "Jiná návěst", "Anderer Signalbegriff")}, html("option", {value:"", textContent:say("Another aspect…", "Jiná návěst…", "Anderer Signalbegriff…")}),
    ...aspectsOf(plan, n).slice(1).map(id => html("option", {value:id, disabled:!can(id), textContent:aspectName(n, id) + (can(id) ? "" : say(" (no command)", " (nemá povel)", " (kein Befehl)"))})));
  s.onchange = () => { const id = s.value; s.value = ""; if (id) command(`signal ${i} ${id}`); };
  return [s];
}

/// A command is one output [address, straight], or a list of those that mean the aspect only
/// together, see `Command` in signals.rs.
const outputsOf = c => !c ? [] : Array.isArray(c[0]) ? c : [c];
const ownCommands = n => n.commands ? Object.values(n.commands) : [n.stop, ...Object.values(n.proceed)].filter(Boolean);
/// Also those of the distant signal on its mast
const commandsOf = n => [...ownCommands(n), ...Object.values(n.distant_commands || {})];
/// Addresses whose positions together make an aspect; null = every aspect has a command of its own
function combined(n) {
  const all = ownCommands(n).map(outputsOf).reduce((a, b) => b.length > a.length ? b : a, []);
  return all.length > 1 ? all.map(o => o[0]) : null;
}
/// Combinations are numbered as in the tables of decoders: straight is 1, the first address 1, the next 2, 4…
const combination = (addresses, k) => addresses.map((a, i) => [a, !!(k >> i & 1)]);
const numberOf = c => outputsOf(c).reduce((k, o, i) => k + (o[1] ? 1 << i : 0), 0);
const signsOf = c => outputsOf(c).map(o => o[1] ? "+" : "−").join(" ");
const MOST_ADDRESSES = 5;
/// "200-202" or "200, 202"; null = not 2 to 5 different addresses
function readAddresses(t) {
  const all = [];
  for (const part of t.trim().split(/[\s,;]+/)) {
    const m = /^(\d+)(?:[-–](\d+))?$/.exec(part);
    if (!m || +(m[2] || m[1]) - m[1] > MOST_ADDRESSES) return null;
    for (let a = +m[1]; a <= +(m[2] || m[1]); a++) all.push(a);
  }
  return all.length > 1 && all.length <= MOST_ADDRESSES && new Set(all).size === all.length && all.every(a => a >= 1 && a <= 2048) ? all : null;
}
const writeAddresses = all => all.every((a, i) => !i || a === all[i - 1] + 1) ? `${all[0]}–${all[all.length - 1]}` : all.join(", ");

/// Table of commands in the editor, main signals have it divided by the speed. `get` and `set`
/// work with the command of one aspect, `change` runs a change of the plan and redraws, `reject`
/// says what is wrong. The first aspect is the one that stops or warns.
function commandTable(n, ids, get, set, change, reject) {
  const {others, parts} = signalling(), groupOf = id => others.includes(id) ? -1 : aspectParts(id).limit, divided = ids.some(id => groupOf(id) > 0) && !n.shunting && !parts;
  const heading = group => html("tr", {}, html("th", {colSpan:4, scope:"rowgroup", textContent:group > 0 ? say(`Speed ${group}`, `Rychlost ${group}`, `Geschwindigkeit ${group}`) : group ? say("Other aspects", "Další návěsti", "Weitere Begriffe") : say("Without a speed limit", "Bez omezení rychlosti", "Ohne Geschwindigkeitsbegrenzung")}));
  const addresses = combined(n);
  const own = (id, name) => {
    const c = get(id);
    const address = html("input", {value:c ? c[0] : "", inputMode:"numeric", autocomplete:"off", ariaLabel:`${name}: ${say("address", "adresa", "Adresse")}`});
    const position = html("select", {disabled:!c, ariaLabel:`${name}: ${say("position", "poloha", "Stellung")}`},
      html("option", {value:"1", textContent:say("straight", "přímo", "gerade")}), html("option", {value:"0", textContent:say("diverging", "odbočkou", "abzweigend")}));
    position.value = c && !c[1] ? "0" : "1";
    address.onchange = () => {
      const t = address.value.trim();
      if (t && !(/^\d+$/.test(t) && +t >= 1 && +t <= 2048)) return reject(say("The address of a signal is 1 to 2048.", "Adresa návěstidla je 1 až 2048.", "Die Adresse eines Signals ist 1 bis 2048."));
      change(() => set(id, t ? [+t, c ? c[1] : id !== ids[0]] : null));
    };
    position.onchange = () => change(() => set(id, [c[0], position.value === "1"]));
    return [html("td", {}, address), html("td", {}, position)];
  };
  const together = (id, name) => {
    const c = get(id), same = c && outputsOf(c).map(o => o[0]).join() === addresses.join();
    const all = Array.from({length:1 << addresses.length}, (_, k) => combination(addresses, k));
    const list = html("select", {className:"combination", ariaLabel:`${name}: ${say("combination", "kombinace", "Kombination")}`},
      ...(id === ids[0] ? [] : [html("option", {value:"", textContent:say("none", "nemá", "keine")})]),
      // only a plan put together by hand has such a command
      ...(c && !same ? [html("option", {value:"own", textContent:outputsOf(c).map(o => o[0] + (o[1] ? "+" : "−")).join(" ")})] : []),
      ...all.map((k, i) => html("option", {value:i, textContent:`${i}: ${signsOf(k)}`})));
    list.value = !c ? "" : same ? numberOf(c) : "own";
    list.onchange = () => { if (list.value !== "own") change(() => set(id, list.value === "" ? null : all[list.value])); };
    return [html("td", {colSpan:2}, list)];
  };
  return html("table", {className:"aspects"}, html("tbody", {}, ...ids.flatMap((id, i) => {
    const name = aspectName(n, id), group = groupOf(id);
    const row = html("tr", {}, html("td", {}, signalPicture(n, id)), html("td", {textContent:aspectName(n, id, divided)}), ...(addresses ? together : own)(id, name));
    return divided && (!i || group !== groupOf(ids[i - 1])) ? [heading(group), row] : [row];
  })));
}
/// Fields with all commands of a signal. A main signal in two parts has two tables.
function signalFields(p, n, free, change, reject) {
  if (!signallingOf(p).parts || n.commands || n.shunting) return signalCommands(p, n, free, change, reject);
  // each part looks as if it stood alone
  const main = {name:n.name, get stop() { return n.stop; }, set stop(c) { n.stop = c; }, get proceed() { return n.proceed; }, set proceed(all) { n.proceed = all; }};
  const distant = {onMast:true, get commands() { return n.distant_commands || {}; }, set commands(all) { if (Object.keys(all).length) n.distant_commands = all; else delete n.distant_commands; }};
  return [...signalCommands(p, main, free, change, reject), html("label", {className:"inline"}, html("input", {type:"checkbox", id:"announces", checked:!!n.announces, onchange:e => change(() => { if (e.target.checked) n.announces = true; else { delete n.announces; delete n.distant_commands; } })}),
    say("Has a distant signal for the next one on its mast", "Má na stožáru předvěst dalšího návěstidla", "Hat ein Vorsignal für das nächste Signal am Mast")),
    ...(n.announces ? [html("h4", {textContent:say("Commands for the distant signal on the mast", "Povely pro předvěst na stožáru", "Befehle für das Vorsignal am Mast")}), ...signalCommands(p, distant, free, change, reject)] : [])];
}
/// The table and above it the choice how the decoder gets its aspects. `free` = an address for a
/// signal that has none yet.
function signalCommands(p, n, free, change, reject) {
  const distant = !!n.commands, ids = distant ? distantAspects(p, n) : aspectsOf(p, n), addresses = combined(n);
  const get = id => distant ? n.commands[id] : id === "stop" ? n.stop : n.proceed[id];
  const put = (id, c) => { if (!distant && id === "stop") n.stop = c; else { const all = {...(distant ? n.commands : n.proceed)}; if (c) all[id] = c; else delete all[id]; if (distant) n.commands = all; else n.proceed = all; } };
  const set = (id, c) => {
    // the simplest signal: one address, two positions
    if (id === ids[0] && c && !ownCommands(n).length) put(distant ? ids[ids.length - 1] : n.shunting ? "shunting" : "clear", [c[0], true]);
    put(id, c);
    if (id === ids[0] && !c) { if (distant) n.commands = {}; else n.proceed = {}; }
  };
  const turn = on => {
    let has = ids.filter(get);
    if (has.length > 1 << MOST_ADDRESSES) return reject(say("Five addresses have 32 combinations. Clear some of the aspects first.", "Pět adres má 32 kombinací. Nejdřív některé návěsti vymažte.", "Fünf Adressen haben 32 Kombinationen. Löschen Sie zuerst einige Begriffe."));
    if (has.length < 2) has = [ids[0], distant ? ids[ids.length - 1] : n.shunting ? "shunting" : "clear"];
    const first = Math.min(...ownCommands(n).flatMap(outputsOf).map(o => o[0]), Infinity), start = first === Infinity ? free() : first;
    const count = Math.max(2, Math.ceil(Math.log2(has.length))), all = Array.from({length:count}, (_, i) => start + i);
    change(() => has.forEach((id, i) => put(id, on ? combination(all, i) : [start + (i >> 1), !!(i & 1)])));
  };
  const table = commandTable(n, ids, get, set, change, reject);
  const choice = html("label", {className:"inline"}, html("input", {type:"checkbox", id:n.onMast ? "combined-distant" : "combined", checked:!!addresses, onchange:e => turn(e.target.checked)}),
    say("The decoder puts an aspect together from several addresses", "Dekodér skládá návěst z několika adres", "Der Decoder setzt einen Begriff aus mehreren Adressen zusammen"));
  if (!addresses) return [choice, table];
  const list = html("input", {id:n.onMast ? "addresses-distant" : "addresses", value:writeAddresses(addresses), autocomplete:"off"});
  list.onchange = () => {
    const all = readAddresses(list.value);
    if (!all) return reject(say("Enter 2 to 5 different addresses from 1 to 2048, for example 200-202.", "Zadejte 2 až 5 různých adres od 1 do 2048, například 200-202.", "Geben Sie 2 bis 5 verschiedene Adressen von 1 bis 2048 ein, zum Beispiel 200-202."));
    // numbers of the combinations stay; what does not fit into fewer addresses is left out
    change(() => { for (const id of ids.filter(get)) { const k = numberOf(get(id)); put(id, k < 1 << all.length ? combination(all, k) : id === ids[0] ? combination(all, 0) : null); } });
  };
  const swap = html("button", {type:"button", textContent:say("Swap + and −", "Prohodit + a −", "+ und − vertauschen"), onclick:() => change(() => { for (const id of ids.filter(get)) put(id, outputsOf(get(id)).map(([a, on]) => [a, !on])); })});
  return [choice, html("label", {}, say("Addresses", "Adresy", "Adressen"), list), swap,
    html("p", {textContent:say("+ is straight, − is diverging, in the order of the addresses. The number is that of the combination in the table of the decoder: the first address counts 1, the next ones 2, 4, 8 and 16.", "+ je přímo, − je odbočkou, v pořadí adres. Číslo je pořadí kombinace v tabulce dekodéru: první adresa má hodnotu 1, další 2, 4, 8 a 16.", "+ ist gerade, − ist abzweigend, in der Reihenfolge der Adressen. Die Zahl ist die Nummer der Kombination in der Tabelle des Decoders: Die erste Adresse zählt 1, die nächsten 2, 4, 8 und 16.")}), table];
}

// --- distant signals: hollow, they never stop a train
let distantViews = [];
const distantName = i => {
  const [, main] = state && state.distant[i] || [], n = main === undefined || main === null ? null : plan.signals[main], repeats = (plan.distant_signals[i] || {}).repeats;
  return [repeats ? say("Repeating distant signal", "Opakovací předvěst", "Vorsignalwiederholer") : say("Distant signal", "Předvěst", "Vorsignal"), n && n.name].filter(Boolean).join(" ");
};
const distantShape = ({x, y, left, repeats}) => {
  const k = left ? -1 : 1;
  return `M${x - 4 * k} ${y - 7}Q${x + 5 * k} ${y - 5} ${x + 5 * k} ${y}Q${x + 5 * k} ${y + 5} ${x - 4 * k} ${y + 7}Z${repeats ? `M${x - 9 * k} ${y - 7}V${y + 7}` : ""}`;
};
function drawDistantSignals(p, s) {
  distantViews = (p.distant_signals || []).map((d, i) => {
    const g = svg("g", {"data-list":"distant_signals", "data-i":i}, s), {x, y} = d, t = svg("title", {}, g);
    svg("path", {class:"mark", d:distantShape(d)}, g);
    svg("rect", {x:x - 12, y:y - 13, width:24, height:26, class:"touch"}, g);
    return {g, t};
  });
}
function refreshDistantSignals(alive) {
  distantViews.forEach(({g, t}, i) => {
    const [aspect] = alive && state.distant[i] || [];
    const shown = `distant${!aspect ? " unknown" : aspectParts(aspect).next === "caution" ? "" : " proceed"}${editor && editor.isSelected(g) ? " selected" : ""}`;
    if (g.getAttribute("class") !== shown) g.setAttribute("class", shown);
    text(t, editor ? say("Distant signal", "Předvěst", "Vorsignal") : `${distantName(i)}: ${inside(aspectName((editor ? editor.p : plan).distant_signals[i], aspect))}`);
  });
}

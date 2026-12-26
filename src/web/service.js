"use strict";
// What is known about a locomotive besides the plan: its picture, hours of running,
// cleaning of the wheels, its real speed and where it stops.

const recordOf = address => (state && state.upkeep.locomotives[address]) || null;

// --- pictures
const pictureOf = address => { const n = state && state.upkeep.pictures[address]; return n ? `/picture/${address}/${n}` : ""; };
function showPicture(img, address) {
  const src = pictureOf(address);
  if (img.dataset.src === src) return;
  img.dataset.src = src; img.hidden = !src;
  if (src) img.src = src; else img.removeAttribute("src");
}
/// A drawing as a small PNG, so that it can be stored and shown everywhere
async function drawnPicture(kind, colors) {
  const url = URL.createObjectURL(drawingFile(kind, colors)), img = new Image();
  try {
    img.src = url;
    await img.decode();
    const c = document.createElement("canvas"), by = Math.min(1, 480 / img.naturalWidth);
    c.width = Math.round(img.naturalWidth * by); c.height = Math.round(img.naturalHeight * by);
    c.getContext("2d").drawImage(img, 0, 0, c.width, c.height);
    const png = await new Promise((ok, no) => c.toBlob(b => b ? ok(b) : no(), "image/png"));
    return new Blob([noted(new Uint8Array(await png.arrayBuffer()), [kind, ...colors].join(" "))], {type:"image/png"});
  } finally { URL.revokeObjectURL(url); }
}
// The PNG has a note with the kind and the colors, so that they can be changed later. It is
// an ordinary text chunk right after the header, other programs skip it.
const NOTE = "tEXtHradlo\0", HEADER = 33;
function noted(png, text) {
  const data = new TextEncoder().encode(NOTE + text), chunk = new Uint8Array(data.length + 8), numbers = new DataView(chunk.buffer);
  let crc = ~0;
  for (const b of data) { crc ^= b; for (let i = 0; i < 8; i++) crc = crc >>> 1 ^ (crc & 1 ? 0xedb88320 : 0); }
  numbers.setUint32(0, data.length - 4); chunk.set(data, 4); numbers.setUint32(data.length + 4, ~crc);
  const all = new Uint8Array(png.length + chunk.length);
  all.set(png.subarray(0, HEADER)); all.set(chunk, HEADER); all.set(png.subarray(HEADER), HEADER + chunk.length);
  return all;
}
/// Kind and colors of a stored drawing; null = an older one or a picture of the user
async function noteOf(src) {
  try {
    const png = await (await fetch(src)).arrayBuffer(), length = new DataView(png).getUint32(HEADER);
    const text = new TextDecoder().decode(new Uint8Array(png, HEADER + 4, length + 4));
    const [kind, ...colors] = text.startsWith(NOTE) ? text.slice(NOTE.length).split(" ") : [];
    return Object.hasOwn(DRAWINGS, kind || "") && colors.length === 2 && colors.every(c => /^#[0-9a-f]{6}$/.test(c)) ? {kind, colors} : null;
  } catch { return null; }
}

/// Usual colors of rail vehicles
const PAINTS = [["#a5342b", say("red", "červená", "Rot")], ["#7c2a2e", say("dark red", "tmavě červená", "Dunkelrot")], ["#c9772a", say("orange", "oranžová", "Orange")], ["#d9b441", say("yellow", "žlutá", "Gelb")],
  ["#4d8a3d", say("light green", "světle zelená", "Hellgrün")], ["#2f5a46", say("dark green", "tmavě zelená", "Dunkelgrün")], ["#2f7470", say("blue-green", "modrozelená", "Blaugrün")], ["#5c93b8", say("light blue", "světle modrá", "Hellblau")],
  ["#2f6086", say("blue", "modrá", "Blau")], ["#6b3f35", say("brown", "hnědá", "Braun")], ["#ddd3b6", say("cream", "krémová", "Creme")], ["#d5d7d6", say("light gray", "světle šedá", "Hellgrau")], ["#7b8082", say("gray", "šedá", "Grau")], ["#3f4446", say("black", "černá", "Schwarz")]];
/// The part of the dialog of a locomotive with its drawing. It is saved after the plan.
function pictureChoice(address, error, wagon = false) {
  let chosen = null;                                 // null = no change, "" = remove it
  let kind = null, turn = 0, own = false;            // own = the colors were chosen by hand
  const img = html("img", {className:"loco", alt:""}), src = address ? pictureOf(address) : "";
  const remove = html("button", {type:"button", textContent:say("Remove the icon", "Odebrat ikonu", "Icon entfernen"), onclick:() => { turn++; chosen = ""; kind = null; mark(); show(""); }});
  const colors = [say("Main color", "Hlavní barva", "Hauptfarbe"), say("Second color", "Druhá barva", "Zweite Farbe")].map(name => {
    const other = html("input", {type:"color", title:say("Another color", "Jiná barva", "Andere Farbe"), ariaLabel:`${name}: ${say("another color", "jiná barva", "andere Farbe")}`, oninput:() => { own = true; paint(); }});
    const paints = PAINTS.map(([c, title]) => { const b = html("button", {type:"button", title, ariaLabel:`${name}: ${title}`, onclick:() => { own = true; other.value = c; paint(); }}); b.style.background = c; return b; });
    return {other, paints, line:html("div", {className:"paints"}, html("span", {textContent:name}), ...paints, other)};
  });
  const tint = html("div", {className:"colors"}, ...colors.map(c => c.line));
  const kinds = Object.entries(DRAWINGS).filter(([k]) => WAGONS.has(k) === wagon).map(([k, [name, , usual]]) => [k, html("button", {type:"button", title:name, ariaLabel:name, onclick:() => { kind = k; if (!own) setColors(usual); paint(); }}, html("img", {alt:"", src:`data:image/svg+xml,${encodeURIComponent(drawingText(k))}`}))]);
  const gallery = html("div", {className:"drawings", hidden:true}, ...kinds.map(k => k[1]));
  const draw = html("button", {type:"button", textContent:say("Icon", "Ikona", "Icon"), onclick:() => { gallery.hidden = !gallery.hidden; draw.setAttribute("aria-expanded", !gallery.hidden); }});
  draw.setAttribute("aria-expanded", false);
  const setColors = values => colors.forEach((c, i) => c.other.value = values[i]);
  /// Shows what is chosen; there is nothing to color without a drawing
  function mark() {
    tint.hidden = !kind;
    for (const [k, b] of kinds) setPressed(b, k === kind);
    for (const c of colors) c.paints.forEach((b, i) => setPressed(b, PAINTS[i][0] === c.other.value));
  }
  async function paint() {
    const now = ++turn;
    mark();
    const drawn = await drawnPicture(kind, colors.map(c => c.other.value));
    if (now === turn) { chosen = drawn; show(URL.createObjectURL(drawn)); error.textContent = ""; }
  }
  const show = src => { img.hidden = remove.hidden = !src; if (src) img.src = src; };
  show(src); mark();
  if (src) noteOf(src).then(n => { if (n && !turn) { kind = n.kind; own = true; setColors(n.colors); mark(); } });
  return {
    box:html("div", {className:"picture"}, img, draw, remove, tint, gallery),
    async save(address) {
      if (chosen === null) return null;
      try {
        const o = await fetch(`/picture/${address}`, {method:"POST", headers:{"X-Hradlo-Panel":"1"}, body:chosen});
        return o.ok ? null : await o.text();
      } catch { return say("the program does not respond", "program neodpovídá", "das Programm antwortet nicht"); }
    },
  };
}

// --- real speed
/// Centimetres in a second at the percentage of full speed, as in service.rs; null = not measured
function modelSpeed(address, percent) {
  const r = recordOf(address), all = r ? r.speeds : [];
  if (!all.length) return null;
  const i = all.findIndex(s => s[0] >= percent);
  if (i <= 0) { const s = i < 0 ? all[all.length - 1] : all[0]; return s[1] * percent / s[0]; }
  const a = all[i - 1], b = all[i];
  return a[1] + (b[1] - a[1]) * (percent - a[0]) / (b[0] - a[0]);
}
/// In km/h of the real train when the scale is known
const speedText = cm => cm === null ? "" : state.upkeep.scale ? `${Math.round(cm * state.upkeep.scale * .036)} km/h` : `${(Math.round(cm * 10) / 10).toLocaleString(LOCALE)} cm/s`;
const realSpeed = (address, step) => state ? speedText(modelSpeed(address, step / 1.26)) : "";

const SCALES = [[45, "0"], [87, "H0"], [120, "TT"], [160, "N"], [220, "Z"]];
function scaleChoice(onChange) {
  const now = state.upkeep.scale, all = SCALES.some(s => s[0] === now) || !now ? SCALES : [...SCALES, [now, ""]];
  return html("select", {onchange:async e => { if (await command(`scale ${e.target.value}`)) onChange(); }}, html("option", {value:0, textContent:say("not set", "nezadané", "nicht eingestellt"), selected:!now}),
    ...all.map(([n, name]) => html("option", {value:n, textContent:name ? `${name} (1:${n})` : `1:${n}`, selected:n === now})));
}

async function measure(request) {
  try {
    const o = await fetch("/measure", {method:"POST", headers:request.do === "start" ? drivingHeaders() : {"X-Hradlo-Panel":"1"}, body:JSON.stringify(request)}), t = await o.text();
    return o.ok ? {answer:t} : {error:capital(t) + "."};
  } catch { return {error:say("The program does not respond.", "Program neodpovídá.", "Das Programm antwortet nicht.")}; }
}

let speedView = null;                                // the open dialog, drawn again when something changes
function openSpeeds(address) {
  speedView = {address, key:null, left:20, saved:false, times:null, error:""};
  refreshSpeeds();
  $("#dialog").showModal();
}
function refreshSpeeds() {
  if (!speedView) return;
  const v = speedView, a = v.address, {measuring, scale} = state.upkeep, r = recordOf(a), now = measuring.now, stop = measuring.stops[a];
  const key = JSON.stringify([r && [r.speeds, r.braking], now, stop, scale, v.times, v.error, version]);
  if (key === v.key) return;
  v.key = key;
  const again = () => { v.key = null; refreshSpeeds(); };
  const button = (textContent, onclick, className = "ctl") => html("button", {type:"button", textContent, onclick, className});
  const parts = [html("h3", {textContent:`${say("Speed and stopping", "Rychlost a zastavování", "Geschwindigkeit und Anhalten")}: ${locoName(a)}`})];
  if (now && now.address === a) {
    parts.push(html("p", {textContent:say(`Measuring: ride ${now.ride} of ${now.rides}, ${now.percent} %.`, `Měří se: jízda ${now.ride} z ${now.rides}, ${now.percent} %.`, `Messung: Fahrt ${now.ride} von ${now.rides}, ${now.percent} %.`)}),
      button(say("End the measuring", "Ukončit měření", "Messung beenden"), () => measure({do:"stop"})));
  } else {
    if (r && r.speeds.length) {
      parts.push(html("table", {className:"speeds"}, html("tbody", {}, ...r.speeds.map(([p, cm]) => html("tr", {}, html("td", {className:"num", textContent:`${p} %`}), html("td", {className:"num", textContent:speedText(cm)}))))),
        html("label", {className:"inline"}, say("Scale", "Měřítko", "Maßstab"), scaleChoice(again)));
    } else parts.push(html("p", {textContent:say("The speed has not been measured yet.", "Rychlost ještě není změřená.", "Die Geschwindigkeit wurde noch nicht gemessen.")}));
    if (!isAutomatic(a)) parts.push(button(r && r.speeds.length ? say("Measure again…", "Změřit znovu…", "Erneut messen…") : say("Measure the speed…", "Změřit rychlost…", "Geschwindigkeit messen…"), () => { $("#dialog").close(); openJourney(a, true); }));
    if (r && r.speeds.length) parts.push(...stopParts(v, r, stop, again));
  }
  if (v.error) parts.push(html("p", {className:"error", textContent:v.error}));
  parts.push(html("div", {className:"actions"}, button(say("Close", "Zavřít", "Schließen"), () => $("#dialog").close(), "")));
  $("#dialog").replaceChildren(html("div", {className:"known"}, ...parts)); placeMessages();
}
/// Where it stopped, and from that the times for its timetable
function stopParts(v, r, stop, again) {
  const a = v.address, parts = [html("h4", {textContent:say("Stopping", "Zastavování", "Anhalten")})];
  const number = (value, ariaLabel) => html("input", {type:"number", min:0, max:2000, step:1, value, ariaLabel});
  if (stop && !v.saved) {
    const cm = number("", say("Centimetres from the beginning of the track", "Centimetrů od začátku koleje", "Zentimeter vom Gleisanfang"));
    parts.push(html("p", {textContent:say(`It stopped on track ${trackName(stop[0])}. Measure how far its front is from the beginning of the track.`, `Zastavila na koleji ${trackName(stop[0])}. Změřte, jak daleko je její čelo od začátku koleje.`, `Die Lok hat auf Gleis ${trackName(stop[0])} angehalten. Messen Sie, wie weit ihre Spitze vom Gleisanfang entfernt ist.`)}),
      html("div", {className:"track"}, cm, "cm", html("button", {type:"button", className:"ctl", textContent:say("Save", "Uložit", "Speichern"), onclick:async () => {
        const o = cm.value === "" ? {error:say("Fill in the distance.", "Vyplňte vzdálenost.", "Geben Sie die Entfernung ein.")} : await measure({do:"stands", address:a, cm:+cm.value});
        v.error = o.error || ""; v.saved = !o.error; again();
      }})));
  } else if (v.saved) parts.push(html("p", {textContent:say("The place where it stopped is saved.", "Místo zastavení je uložené.", "Die Stelle, an der sie angehalten hat, ist gespeichert.")}));
  else if (!r.braking) parts.push(html("p", {textContent:say("Where it stops can be set after the next measuring.", "Místo zastavení půjde nastavit po dalším měření.", "Wo sie anhält, lässt sich nach der nächsten Messung einstellen.")}));
  const t = plan.trains.find(t => t.address === a);
  if (!r.braking || !t) return parts;
  const left = number(v.left, say("Centimetres from the end of the track", "Centimetrů od konce koleje", "Zentimeter vom Gleisende"));
  parts.push(html("div", {className:"track"}, say("Stop", "Zastavit", "Anhalten"), left, say("cm from the end of the track", "cm před koncem koleje", "cm vor dem Gleisende"), html("button", {type:"button", textContent:say("Compute the times", "Spočítat časy", "Zeiten berechnen"), onclick:async () => {
    v.left = +left.value;
    const o = await measure({do:"times", address:a, left:v.left});
    v.error = o.error || ""; v.times = o.error ? null : JSON.parse(o.answer).map(([stop, sensor, before, now]) => ({stop, sensor, before, now, use:before !== now})); again();
  }})));
  if (!v.times) return parts;
  if (!v.times.length) return [...parts, html("p", {textContent:say("The tracks of its timetable have no lengths filled in.", "Koleje v jízdním řádu nemají vyplněnou délku.", "Für die Gleise ihres Fahrplans sind keine Längen eingetragen.")})];
  const s = n => `${n.toLocaleString(LOCALE)} s`;
  parts.push(html("div", {className:"places"}, ...v.times.map(x => html("label", {}, html("input", {type:"checkbox", checked:x.use, onchange:e => x.use = e.target.checked}), html("b", {textContent:trackName(x.sensor)}), html("span", {className:"where", textContent:`${s(x.before)} → ${s(x.now)}`})))),
    html("p", {textContent:say("The lengths of tracks have to be right. Watch the first ride with the new times.", "Délky kolejí musí být správné. První jízdu s novými časy sledujte.", "Die Gleislängen müssen stimmen. Beobachten Sie die erste Fahrt mit den neuen Zeiten.")}),
    html("button", {type:"button", className:"primary", textContent:say("Use the ticked times", "Použít zaškrtnuté časy", "Angehakte Zeiten übernehmen"), onclick:async () => {
      const p = copy(plan), train = p.trains.find(t => t.address === a);
      for (const x of v.times.filter(x => x.use)) train.stops[x.stop].tracks.find(k => k.sensor === x.sensor).time = x.now;
      const error = await savePlan(p);
      v.error = error ? say("Not saved: ", "Neuloženo: ", "Nicht gespeichert: ") + error : ""; if (!error) { v.times = null; toast(say("The stopping times are saved.", "Časy zastavení jsou uložené.", "Die Anhaltezeiten sind gespeichert.")); }
      again();
    }}));
  return parts;
}

// --- hours of running
let serviceView = null;
function openService() {
  serviceView = {key:null};
  refreshService();
  $("#dialog").showModal();
}
function refreshService() {
  const {locomotives, cleanAfter} = state.upkeep, due = plan.locomotives.filter(l => (recordOf(l.address) || {}).due).length;
  text($("#service"), due ? `${say("Service", "Servis", "Wartung")} (${due})` : say("Service", "Servis", "Wartung"));
  $("#service").classList.toggle("due", due > 0);
  $("#service").title = due ? say("Locomotives whose wheels should be cleaned", "Lokomotivy, kterým je potřeba vyčistit kola", "Loks, deren Räder gereinigt werden sollten") : "";
  refreshSpeeds();
  const key = JSON.stringify([locomotives, cleanAfter, version]);
  if (!serviceView || key === serviceView.key || $("#dialog").contains(document.activeElement) && document.activeElement.type === "number") return;
  serviceView.key = key;
  const hours = h => `${h.toLocaleString(LOCALE)} h`, since = l => (recordOf(l.address) || {since:0}).since;
  const rows = plan.locomotives.slice().sort((a, b) => since(b) - since(a) || a.name.localeCompare(b.name, LOCALE)).map(l => {
    const r = recordOf(l.address) || {hours:0, since:0, cleaned:0, due:false};
    return html("tr", {}, html("td", {}, html("b", {textContent:l.name})), html("td", {className:"num", textContent:hours(r.hours)}), html("td", {className:"num" + (r.due ? " due" : ""), textContent:hours(r.since)}),
      html("td", {textContent:r.cleaned ? new Date(r.cleaned).toLocaleDateString(LOCALE) : "–"}), html("td", {}, html("button", {type:"button", textContent:say("Cleaned", "Vyčištěno", "Gereinigt"), onclick:() => command(`cleaned ${l.address}`)})));
  });
  const after = html("input", {type:"number", min:0, max:1000, value:cleanAfter, onchange:e => command(`clean-after ${Math.min(1000, Math.max(0, Math.round(+e.target.value || 0)))}`)});
  $("#dialog").replaceChildren(html("div", {className:"known"}, html("h3", {textContent:say("Service of locomotives", "Servis lokomotiv", "Wartung der Loks")}),
    rows.length ? html("table", {className:"service"}, html("thead", {}, html("tr", {}, ...[["", ""], [say("Hours", "Najeto", "Stunden"), "num"], [say("Since cleaning", "Od čištění", "Seit der Reinigung"), "num"], [say("Cleaned", "Vyčištěno", "Gereinigt"), ""], ["", ""]].map(([textContent, className]) => html("th", {textContent, className})))), html("tbody", {}, ...rows)) : html("p", {textContent:say("There is no locomotive yet.", "Zatím tu není žádná lokomotiva.", "Es gibt noch keine Lok.")}),
    html("label", {className:"inline"}, say("Remind of cleaning the wheels after", "Připomenout čištění kol po", "An die Reinigung der Räder erinnern nach"), after, say("hours (0 = never)", "hodinách (0 = nikdy)", "Stunden (0 = nie)")),
    html("div", {className:"actions"}, html("button", {type:"button", className:"primary", textContent:say("Close", "Zavřít", "Schließen"), onclick:() => $("#dialog").close()}))));
  placeMessages();
}
$("#service").onclick = openService;
$("#dialog").addEventListener("close", () => serviceView = speedView = null);

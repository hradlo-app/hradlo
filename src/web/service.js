"use strict";
// What is known about a locomotive besides the plan: its picture, hours of running,
// cleaning of the wheels, its real speed and where it stops.

const recordOf = address => (state && state.upkeep.locomotives[address]) || null;

// --- pictures
const pictureOf = address => { const n = state && state.upkeep.pictures[address]; return !n ? "" : isDemo ? window.hradloDemo.pictures[address] : `/picture/${address}/${n}`; };
/// Gray vehicles for those without an icon, so that no row of the list is empty
const NO_PICTURE = {}, noPicture = kind => NO_PICTURE[kind] ??= URL.createObjectURL(drawingFile(kind, ["#8a8a8a", "#8a8a8a"]));
/// `usual` is the kind shown when there is no icon; without it nothing is
function showPicture(img, address, usual = null) {
  const own = pictureOf(address), src = own || (usual ? noPicture(usual) : "");
  img.classList.toggle("none", !own);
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
    img, changed:() => chosen !== null, box:html("div", {className:"picture"}, img, draw, remove, tint, gallery),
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
/// The scale belongs to the plan; until it has one, that from an older version counts. 0 = not known
const scaleNow = () => (editor ? editor.p : plan).scale ?? state.upkeep.scale;
/// In km/h of the real train when the scale is known
const speedText = cm => cm === null ? "" : scaleNow() ? `${Math.round(cm * scaleNow() * .036)} km/h` : `${(Math.round(cm * 10) / 10).toLocaleString(LOCALE)} cm/s`;
const realSpeed = (address, step) => state ? speedText(modelSpeed(address, step / 1.26)) : "";

/// Has Hradlo everything to find out the real speed of the locomotive?
const knowsSpeed = address => scaleNow() > 0 && ((recordOf(address) || {}).speeds || []).length > 0;
/// Percentage of full speed of an automatic train on the line in the section, as `line_speed` in automation.rs
function sectionSpeed(u, address, train) {
  if (u.slow) return train.station_speed;
  if (!u.max_kmh) return train.line_speed;
  if (knowsSpeed(address)) for (let p = train.line_speed; p >= train.station_speed; p--) if (modelSpeed(address, p) * scaleNow() * .036 < u.max_kmh + .5) return p;
  return train.station_speed;
}

const SCALES = [[45, "0"], [87, "H0"], [120, "TT"], [160, "N"], [220, "Z"]];
function scaleChoice(onChange) {
  const now = scaleNow(), all = SCALES.some(s => s[0] === now) || !now ? SCALES : [...SCALES, [now, ""]];
  return html("select", {onchange:async e => {
    const scale = +e.target.value;
    if (editor) return editor.change(p => p.scale = scale);
    const error = await savePlan({...copy(plan), scale});
    if (error) toast(say("Not saved: ", "Neuloženo: ", "Nicht gespeichert: ") + error);
    onChange();
  }}, html("option", {value:0, textContent:say("not set", "nezadané", "nicht eingestellt"), selected:!now}),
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
  const v = speedView, a = v.address, {measuring} = state.upkeep, scale = scaleNow(), r = recordOf(a), now = measuring.now, stop = measuring.stops[a];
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
/// Where it stopped, and from that its stopping times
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
  if (!r.braking || !driveOf(a).stops.length) return parts;
  const left = number(v.left, say("Centimetres from the end of the track", "Centimetrů od konce koleje", "Zentimeter vom Gleisende"));
  parts.push(html("div", {className:"track"}, say("Stop", "Zastavit", "Anhalten"), left, say("cm from the end of the track", "cm před koncem koleje", "cm vor dem Gleisende"), html("button", {type:"button", textContent:say("Compute the times", "Spočítat časy", "Zeiten berechnen"), onclick:async () => {
    v.left = +left.value;
    const o = await measure({do:"times", address:a, left:v.left});
    v.error = o.error || ""; v.times = o.error ? null : JSON.parse(o.answer).map(([sensor, from, before, now]) => ({sensor, from, before, now, use:before !== now})); again();
  }})));
  if (!v.times) return parts;
  if (!v.times.length) return [...parts, html("p", {textContent:say("The tracks where it stops have no lengths filled in.", "Koleje, na kterých zastavuje, nemají vyplněnou délku.", "Für die Gleise, auf denen sie anhält, sind keine Längen eingetragen.")})];
  parts.push(html("div", {className:"places"}, ...v.times.map(x => html("label", {}, html("input", {type:"checkbox", checked:x.use, onchange:e => x.use = e.target.checked}), html("b", {textContent:`${trackName(x.sensor)} ${fromSide(x.from)}`}), html("span", {className:"where", textContent:`${inSeconds(x.before)} → ${inSeconds(x.now)}`})))),
    html("p", {textContent:say("The lengths of tracks have to be right. Watch the first ride with the new times.", "Délky kolejí musí být správné. První jízdu s novými časy sledujte.", "Die Gleislängen müssen stimmen. Beobachten Sie die erste Fahrt mit den neuen Zeiten.")}),
    html("button", {type:"button", className:"primary", textContent:say("Use the ticked times", "Použít zaškrtnuté časy", "Angehakte Zeiten übernehmen"), onclick:async () => {
      const p = copy(plan), drive = driveOf(a);
      for (const x of v.times.filter(x => x.use)) setStopTime(drive, x.sensor, x.from, x.now);
      putDrive(p, a, drive);
      const error = await savePlan(p);
      v.error = error ? say("Not saved: ", "Neuloženo: ", "Nicht gespeichert: ") + error : ""; if (!error) { v.times = null; toast(say("The stopping times are saved.", "Časy zastavení jsou uložené.", "Die Anhaltezeiten sind gespeichert.")); }
      again();
    }}));
  return parts;
}

// --- hours of running and cleaning, a part of the form of a locomotive
let serviceView = null;
function serviceBox(address) {
  const input = html("input", {maxLength:200, autocomplete:"off", onkeydown:e => { if (e.key === "Enter") { e.preventDefault(); addWork(); } }});
  // also called before the locomotive is saved, so that a written entry does not get lost
  const addWork = async () => {
    const t = input.value.trim();
    if (t && !await command(`work ${address} ${t}`)) return false;
    input.value = "";
    return true;
  };
  const upkeep = html("div", {className:"upkeep"}), works = html("div", {className:"works"});
  serviceView = {address, key:null, box:upkeep, works, worksKey:null};
  refreshService();
  return {addWork, written:() => !!input.value.trim(), box:html("div", {className:"service"}, upkeep, html("h4", {textContent:say("Entries", "Záznamy", "Einträge")}), works,
    html("div", {className:"new-work"}, html("label", {}, say("What was done", "Co se udělalo", "Was wurde gemacht"), input), html("button", {type:"button", textContent:say("Add entry", "Přidat záznam", "Eintrag hinzufügen"), onclick:addWork})))};
}
/// Entries about maintenance, the latest first
function drawWorks({address, works}, all) {
  const day = ms => new Date(ms).toLocaleDateString(LOCALE), hours = h => `${h.toLocaleString(LOCALE)} h`;
  works.replaceChildren(...[...all].reverse().map(([date, run, text]) => html("div", {className:"work"}, html("span", {textContent:day(date)}), html("span", {textContent:hours(run)}), html("b", {textContent:text}),
    html("button", {type:"button", textContent:say("Delete", "Smazat", "Löschen"), ariaLabel:`${say("Delete", "Smazat", "Löschen")}: ${text}`, onclick:e => {
      const b = e.currentTarget;
      if (b.dataset.sure) command(`forget-work ${address} ${date}`);
      else { b.dataset.sure = 1; b.textContent = b.ariaLabel = say("Really delete?", "Opravdu smazat?", "Wirklich löschen?"); }
    }}))));
}
function refreshService() {
  for (const r of trainRows) r.due.hidden = !(recordOf(r.t.address) || {}).due;
  refreshSpeeds();
  if (!serviceView) return;
  const {address, box} = serviceView, {cleanAfter} = state.upkeep, {works, ...r} = recordOf(address) || {hours:0, since:0, cleaned:0, due:false, works:[]}, key = JSON.stringify([r, cleanAfter]);
  const worksKey = JSON.stringify(works);
  if (worksKey !== serviceView.worksKey) { serviceView.worksKey = worksKey; drawWorks(serviceView, works); }
  if (key === serviceView.key || box.contains(document.activeElement) && document.activeElement.type === "number") return;
  serviceView.key = key;
  const hours = h => `${h.toLocaleString(LOCALE)} h`, line = (label, textContent, className = "") => html("div", {className:"between"}, label, html("span", {textContent, className}));
  const after = html("input", {type:"number", min:0, max:1000, value:cleanAfter, onchange:e => command(`clean-after ${Math.min(1000, Math.max(0, Math.round(+e.target.value || 0)))}`)});
  box.replaceChildren(html("h4", {textContent:say("Service", "Servis", "Wartung")}),
    line(say("Hours", "Najeto", "Betriebsstunden"), hours(r.hours)), line(say("Since cleaning the wheels", "Od čištění kol", "Seit der Reinigung der Räder"), hours(r.since), r.due ? "due" : ""),
    html("div", {className:"between"}, r.cleaned ? say(`Cleaned on ${new Date(r.cleaned).toLocaleDateString(LOCALE)}`, `Vyčištěno ${new Date(r.cleaned).toLocaleDateString(LOCALE)}`, `Gereinigt am ${new Date(r.cleaned).toLocaleDateString(LOCALE)}`) : say("Not cleaned yet", "Zatím nečištěno", "Noch nicht gereinigt"),
      html("button", {type:"button", textContent:say("Cleaned", "Vyčištěno", "Gereinigt"), onclick:() => command(`cleaned ${address}`)})),
    html("label", {className:"inline"}, say("Remind for all locomotives after", "Připomenout u všech lokomotiv po", "Bei allen Loks erinnern nach"), after, say("h (0 = never)", "h (0 = nikdy)", "h (0 = nie)")));
}
$("#dialog").addEventListener("close", () => serviceView = speedView = null);

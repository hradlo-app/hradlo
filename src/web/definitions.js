"use strict";
// Definitions of decoders converted from JMRI (tools/export_decoders.py): what the CVs of
// a decoder mean, and pages of controls made from them. The short keys of the data are
// described by the tool. A CV is a text: "3", or "31=16,32=0,257" with index registers.
let catalogue = null;                       // the index: families with their models
const definitionParts = {};
/// A text that JMRI has in both languages is stored as "English\u0001Czech", German is not there
const inOneLanguage = (key, v) => typeof v === "string" && v.includes("\u0001") ? v.split("\u0001")[LANGUAGE === "cs" ? 1 : 0] : v;
function definitionPart(n) {
  return definitionParts[n] ||= fetch(`/definitions/${n}`).then(async o => { if (!o.ok) throw Error(o.status); return JSON.parse(await o.text(), inOneLanguage); })
    .catch(e => { delete definitionParts[n]; throw e; });
}
const loadCatalogue = async () => catalogue ||= (await definitionPart(0)).families.map((f, i) => ({...f, part:i + 2}));
const sameModel = (f, m, model) => f.m === model.maker && f.f === model.family && m.n === model.model;
/// The family of a chosen model, with the model that replaced it in newer definitions
function findModel(model) {
  for (const f of catalogue) for (const m of f.models) if (sameModel(f, m, model)) {
    const next = m.new && catalogue.find(g => g.f === m.new[0] && g.models.some(n => n.n === m.new[1] && !n.new));
    return next ? {family:next, model:next.models.find(n => n.n === m.new[1])} : {family:f, model:m};
  }
  return null;
}
/// Models that fit what the decoder says about itself; the number of the product decides if
/// known. A module may have a wrong number of the maker, but its product is still right.
function suitableModels(maker, version, product, module = false) {
  const found = [], known = product !== null && product !== undefined;
  for (const family of catalogue || []) if (module ? family.module : family.id === maker) for (const model of family.models)
    if (!model.hidden && model.v.some(([a, b]) => version >= a && version <= b)) found.push({family, model});
  const exact = found.filter(({model}) => known && (model.p || "").split(",").includes(String(product)));
  return exact.length ? exact : found.filter(({family, model}) => family.id === maker && (!model.p || !known));
}
/// Name of a CV in the files of JMRI -> our name, null = not supported
function jmriCv(name, access) {
  const parts = name.split("."), [primary, secondary, first] = access || [];
  if (parts.length === 1) return /^\d+$/.test(name) && +name >= 1 && +name <= 1024 ? String(+name) : null;
  if (parts.length > 3 || !access) return null;
  const target = first ? parts.shift() : parts.pop(), writes = [];
  for (const [i, part] of parts.entries()) {
    const [register, value] = part.includes("=") ? part.split("=") : [[primary, secondary][i], part];
    if (!/^\d+$/.test(value) || !/^\d+$/.test(register || "")) return null;
    writes.push(`${+register}=${+value},`);
  }
  return /^\d+$/.test(target) ? writes.join("") + +target : null;
}

const ON = say("on", "zapnuto", "ein"), OFF = say("off", "vypnuto", "aus");
const lowBit = mask => mask & -mask;
const width = mask => { let n = 0; for (let m = mask / (lowBit(mask) || 1); m; m >>= 1) n++; return n; };

/// Variables and pages of one model
class Definition {
  constructor(data, common, name) {
    const model = this.model = data.models.find(m => m.n === name) || data.models[0], ids = [...(model.p || "").split(","), model.n, data.family];
    this.data = data;
    this.fits = e => !(e.i && !e.i.some(x => ids.includes(x)) || e.x && e.x.some(x => ids.includes(x))
      || model.fns !== undefined && e.mf > model.fns || model.outs !== undefined && e.mo > model.outs);
    this.variables = data.vars.filter(this.fits); this.byName = new Map();
    for (const v of this.variables) if (!this.byName.has(v.n)) this.byName.set(v.n, v);
    if (model.esu) this.esu = esuMap(model);
    // a common page is of no use without its controls, that of a decoder may be a manual
    const useful = (list, words) => list.some(e => e.v || e.fn || words && e.t || [..."crugn"].some(k => Array.isArray(e[k]) && useful(e[k], words)));
    const made = (list, words) => list.filter(p => this.fits(p) && this.shown(p.q, () => undefined)).map(p => ({name:p.n || say("No name", "Bez názvu", "Ohne Namen"), body:this.prune(p.b)})).filter(p => useful(p.body, words));
    const pages = [...made(common, false), ...made(data.pages, true)];
    const seen = new Set(), mark = list => { for (const e of list) { if (e.v) seen.add(this.byName.get(e.v)); for (const k of "crugn") if (Array.isArray(e[k])) mark(e[k]); } };
    pages.forEach(p => mark(p.body));
    const rest = this.variables.filter(v => !seen.has(v) && v.c && !v.n.includes(" controls output "));
    if (rest.length) pages.push({name:say("Others", "Ostatní", "Weitere"), rest});
    // two pages may have the same name
    this.pages = pages.map((p, i) => ({...p, name:pages.findIndex(q => q.name === p.name) < i ? `${p.name} (${pages.slice(0, i + 1).filter(q => q.name === p.name).length})` : p.name}));
  }
  /// Leaves out what this model does not have
  prune(list) {
    const out = [];
    for (const e of list) {
      if (!this.fits(e)) continue;
      if (e.v) { if (this.byName.has(e.v)) out.push(e); continue; }
      if (e.fn) { if (this.esu || this.functionMap().length) out.push(e); continue; }
      const key = ["c", "r", "u", "g"].find(k => Array.isArray(e[k])) || (Array.isArray(e.n) ? "n" : null);
      if (!key) { out.push(e); continue; }
      const inside = this.prune(e[key]);
      if (inside.length) out.push({...e, [key]:inside});
    }
    return out;
  }
  options(v) {
    const pick = list => list.filter(o => !o[2] || this.fits(o[2])).map(o => Array.isArray(o[1]) && v.t !== "k" ? [o[0], pick(o[1])] : o);
    return v.options ||= v.choices || pick(this.data.opts[v.o] || []);
  }
  functionMap() {
    if (this.map) return this.map;
    const {model} = this, outs = [], used = new Set(), rows = [];
    for (let i = 0; i < Math.max(model.outs ?? 20, 1); i++) outs.push({names:[String(i + 1)], name:String(i + 1), label:""});
    for (const [name, label] of model.out || []) {
      const n = /^\d+$/.test(name) ? +name - 1 : -1, [a, b] = label.split("|");
      if (n < 0) outs.push({names:[name], name, label:label.replace("|", " ")});
      else if (label === "|") outs[n] = {names:[], name:"", label:""};
      else outs[n] = {names:[String(n + 1), ...(b === undefined ? [] : [a])], name:b === undefined ? String(n + 1) : a, label:b ?? a};
    }
    const words = {STOP:say("Standing", "Stojí", "Stand"), DRIVE:say("Moving", "Jede", "Fahrt"), FWD:say("Moving forward", "Jede vpřed", "Fahrt vorwärts"), REV:say("Moving backward", "Jede vzad", "Fahrt rückwärts"), FL:"F0"}, ways = [["", ""], ["(f)", say(" forward", " vpřed", " vorwärts")], ["(r)", say(" backward", " vzad", " rückwärts")]];
    for (const base of [...Object.keys(words), ...Array.from({length:69}, (_, i) => "F" + i), ...Array.from({length:29}, (_, i) => "S" + i)]) for (const [mark, way] of ways) {
      const cells = outs.map(o => o ? o.names.flatMap(n => [`${base}${mark} controls output ${n}`, `${base}${mark} controls output ${n}(alt)`]).map(n => this.byName.get(n)).filter(Boolean) : []);
      if (!cells.some(c => c.length)) continue;
      cells.forEach((c, i) => c.length && used.add(i));
      rows.push({name:(words[base] || base.replace(/^S(\d+)/, say("Sensor $1", "Snímač $1", "Sensor $1"))) + way, cells});
    }
    this.columns = [...used].sort((a, b) => a - b).map(i => ({...outs[i], i}));
    return this.map = rows;
  }
  /// CVs that a page or the whole decoder needs
  cvs(variables = this.variables) { return [...new Set(variables.filter(v => !v.wo && v.c).flatMap(v => v.c))]; }
  allCvs() { return [...new Set([...this.cvs(), ...(this.esu ? this.esu.flatMap(r => this.cvs(r.blocks.flatMap(b => b.items))) : [])])]; }
  onPage(page) {
    if (page.rest) return page.rest;
    const out = [], walk = list => { for (const e of list) {
      if (e.v) out.push(this.byName.get(e.v));
      if (e.fn && !this.esu) this.functionMap().forEach(r => r.cells.forEach(c => out.push(...c)));
      for (const [name] of e.q || []) if (this.byName.has(name)) out.push(this.byName.get(name));
      for (const k of "crugn") if (Array.isArray(e[k])) walk(e[k]);
    } };
    walk(page.body);
    for (const v of [...out]) {
      if (v.t === "k") for (const o of this.options(v)) for (const [name] of o[1]) if (this.byName.has(name)) out.push(this.byName.get(name));
      for (const [name] of v.q || []) if (this.byName.has(name)) out.push(this.byName.get(name));
    }
    return out;
  }
  /// Conditions that depend on other values; what is not known is shown
  shown(conditions, value) {
    return (conditions || []).every(([name, relation, wanted]) => {
      const v = this.byName.get(name);
      if (relation === "exists") return !!v === !!wanted;
      const now = v && value(v);
      if (now === undefined) return true;
      return {eq:now === wanted, ne:now !== wanted, gt:now > wanted, lt:now < wanted, ge:now >= wanted, le:now <= wanted}[relation] ?? true;
    });
  }
}
/// The table of functions of newer ESU decoders: rows with conditions and what they switch on.
/// JMRI makes it by a program as well (FnMapPanelESU).
function esuMap(model) {
  const five = model.esu === "V5", fns = five ? 32 : 29, outs = five ? 20 : 12;
  const conditions = [[say("State", "Stav", "Zustand"), say("Moving", "Jede", "Fahrt"), say("Standing", "Stojí", "Stand")], [say("Direction", "Směr", "Richtung"), say("Forward", "Vpřed", "Vorwärts"), say("Backward", "Vzad", "Rückwärts")], ...Array.from({length:fns}, (_, i) => ["F" + i]), [say("Wheel sensor", "Snímač kol", "Radsensor")], ...(five ? [[""]] : []), ...[1, 2, 3, 4].map(i => [say("Sensor ", "Snímač ", "Sensor ") + i])];
  const outputs = [[say("Front light [1]", "Přední světlo [1]", "Licht vorne [1]")], [say("Rear light [1]", "Zadní světlo [1]", "Licht hinten [1]")], ...Array.from({length:outs - 2}, (_, i) => [`AUX${i + 1}${i < 2 ? " [1]" : ""}`]), [say("Front light [2]", "Přední světlo [2]", "Licht vorne [2]")], [say("Rear light [2]", "Zadní světlo [2]", "Licht hinten [2]")], ["AUX1 [2]"], ["AUX2 [2]"]];
  const blocks = [{name:say("When", "Kdy", "Wann"), bits:2, items:conditions, si:five ? 3 : 2, cv:257}, {name:say("Outputs", "Výstupy", "Ausgänge"), bits:1, items:outputs, si:five ? 8 : 2, cv:five ? 257 : 266},
    {name:say("Logic functions", "Logické funkce", "Logische Funktionen"), bits:1, items:Array.from({length:five ? 24 : 16}, () => [""]), si:five ? 8 : 2, cv:five ? 260 : 268},
    {name:say("Sounds", "Zvuky", "Geräusche"), bits:1, items:Array.from({length:five ? 32 : 24}, (_, i) => [say("Sound ", "Zvuk ", "Geräusch ") + (i + 1)]), si:five ? 8 : 2, cv:five ? 263 : 270}];
  for (const [name, label] of model.out || []) {
    const [b, i] = name.includes(",") ? name.split(",").map(Number) : [0, +name];
    let items = b ? blocks[b - 1]?.items : null, n = i - 1;
    if (!b) for (const block of blocks) { if (n < block.items.length) { items = block.items; break; } n -= block.items.length; }
    if (items && n >= 0 && n < items.length) items[n] = label === "|" ? [""] : label.split("|");
  }
  const kept = model.outs ?? outs;
  return Array.from({length:model.fns ?? (five ? 72 : 40)}, (_, row) => ({blocks:blocks.map((b, k) => ({name:b.name, items:b.items.map(([name, on, off], i) => {
    if (!name || k === 1 && i >= kept && i < outs) return null;
    const bit = i * b.bits;
    return {n:`ESU ${row}.${k}.${i}`, l:name, t:"e", c:[`31=16,32=${b.si + (row >> 4)},${b.cv + (row * 16 + (bit >> 3)) % 256}`], m:(1 << b.bits) - 1 << bit % 8,
      choices:b.bits === 2 ? [["–", 0], [on || ON, 1], [off || OFF, 2]] : [[say("No", "Ne", "Nein"), 0], [say("Yes", "Ano", "Ja"), 1]]};
  }).filter(Boolean)}))}));
}

/// Values of the variables: what is known about the CVs together with unfinished edits
class Values {
  constructor(known) { this.known = known; this.edits = {}; }
  /// The byte as it will be, undefined = nobody knows (all) its bits
  byte(cv, mask = 255) {
    const known = this.known(cv), e = this.edits[cv];
    if (!e) return known;
    if (known === undefined) return mask & ~e.mask ? undefined : e.value;
    return known & ~e.mask | e.value & e.mask;
  }
  set(cv, value, mask = 255) {
    const known = this.known(cv), e = this.edits[cv] || {value:0, mask:0};
    const now = {value:e.value & ~mask | value & mask, mask:e.mask | mask};
    if (known !== undefined && (known & ~now.mask | now.value) === known) delete this.edits[cv]; else this.edits[cv] = now;
  }
  edited(v) { return (v.c || []).some((cv, i) => this.edits[cv] && this.edits[cv].mask & this.maskOf(v, i)); }
  maskOf(v, i) { return !v.m ? 255 : Array.isArray(v.m) ? v.m[0] === "r" ? 255 : v.m[i] : v.m; }
  /// The number stored in the decoder for this variable
  get(v) {
    if (v.t === "const") return v.d;
    if (v.t === "k" || !v.c) return undefined;
    let sum = 0, place = 1;
    for (const [i, cv] of v.c.entries()) {
      const mask = this.maskOf(v, i), byte = this.byte(cv, mask);
      if (byte === undefined) return undefined;
      if (Array.isArray(v.m) && v.m[0] === "r") return Math.floor(byte / v.m[1]) % ((v.max ?? 9) + 1);
      sum += place * ((byte & mask) / lowBit(mask)); place *= v.t === "splitHundreds" ? 100 : 2 ** width(mask);
    }
    return sum;
  }
  put(v, number) {
    for (const [i, cv] of v.c.entries()) {
      const mask = this.maskOf(v, i);
      if (Array.isArray(v.m) && v.m[0] === "r") {
        const radix = v.m[1], size = radix * ((v.max ?? 9) + 1), byte = this.byte(cv);
        if (byte !== undefined) this.set(cv, Math.floor(byte / size) * size + number * radix + byte % radix);
        return;
      }
      const base = v.t === "splitHundreds" ? 100 : 2 ** width(mask);
      this.set(cv, number % base * lowBit(mask), mask); number = Math.floor(number / base);
    }
  }
  limits(v) {
    const most = v.t === "splitHundreds" ? 100 ** v.c.length : v.c.reduce((n, _, i) => n * 2 ** width(this.maskOf(v, i)), 1), {factor = 1, offset = 0} = v;
    // JMRI has limits of a value in one CV as it is stored, those of a longer one as it is shown
    return v.t.startsWith("split") ? [Math.max(v.min ?? 0, offset), Math.min(v.max ?? Infinity, (most - 1) * factor + offset)]
      : [(v.min ?? 0) * factor + offset, Math.min(v.max ?? 255, most - 1) * factor + offset];
  }
  count() { return Object.keys(this.edits).length; }
  /// For the program. On the main track only whole bytes can be written.
  changes(main) {
    const out = [], left = [];
    for (const [cv, {value, mask}] of Object.entries(this.edits)) {
      const known = this.known(cv);
      if (mask === 255) out.push({cv, value});
      else if (!main) out.push({cv, value, mask});
      else if (known !== undefined) out.push({cv, value:known & ~mask | value & mask});
      else left.push(cv);
    }
    return {values:out, left};
  }
}

/// Controls of one page. `values` keep the edits, `changed` is called after each of them.
class DefinitionPage {
  constructor(definition, values, page, options) {
    Object.assign(this, {definition, values, page, ...options});
    this.updates = [];
    this.element = page.rest ? this.list(page.rest) : html("div", {className:"page"}, ...page.body.map(e => this.node(e)).filter(Boolean));
    this.refresh();
  }
  value(v) { return this.values.get(v); }
  refresh() { for (const u of this.updates) u(); }
  edit(v, number) { this.values.put(v, number); this.refresh(); this.changed(); }
  /// The address has its own form, which also changes the list of locomotives
  locked(v) { return v.ro || v.t === "la" || v.t === "sa" || (v.c || []).some((cv, i) => ["1", "7", "8", "17", "18"].includes(cv) || cv === "29" && this.values.maskOf(v, i) & 0x20); }
  hint(v, extra) {
    const where = (v.c || []).map((cv, i) => { const m = this.values.maskOf(v, i); return `CV${cv}${m === 255 ? "" : say(` bits ${[7, 6, 5, 4, 3, 2, 1, 0].filter(b => m >> b & 1).join("")}`, ` bity ${[7, 6, 5, 4, 3, 2, 1, 0].filter(b => m >> b & 1).join("")}`, ` Bits ${[7, 6, 5, 4, 3, 2, 1, 0].filter(b => m >> b & 1).join("")}`)}`; });
    return [extra || v.h, where.slice(0, 6).join(say(" and ", " a ", " und ")) + (where.length > 6 ? say(" and others", " a další", " und weitere") : "")].filter(Boolean).join("\n");
  }
  node(e) {
    let out = null;
    const inside = (list, className) => { const parts = list.map(x => this.node(x)).filter(Boolean); return parts.length ? html("div", {className}, ...parts) : null; };
    if (e.v) out = this.control(this.definition.byName.get(e.v), e);
    else if (e.t) out = html("p", {textContent:e.t});
    else if (e.s) out = html("hr");
    else if (e.c) out = inside(e.c, "column");
    else if (e.r) out = inside(e.r, "line");
    else if (e.u) out = inside(e.u, "together");
    else if (e.g) out = this.grid(e.g);
    else if (e.fn) out = this.definition.esu ? this.esu() : this.functions();
    else if (e.a) out = html("p", {textContent:say("The address is changed on the page Overview.", "Adresa se mění na kartě Přehled.", "Die Adresse wird auf der Seite Übersicht geändert.")});
    if (out && e.q) this.updates.push(() => { out.hidden = !this.definition.shown(e.q, v => this.value(v)); });
    return out;
  }
  /// Same rules for places as in JMRI (GridBagLayout with NEXT and CURRENT)
  grid(items) {
    const box = html("div", {className:"cells"}); let x = -1, y = -1;
    const add = list => { for (const e of list) {
      if (e.u) { add(e.u); continue; }
      x = e.gx === "+" ? x + 1 : e.gx === "=" ? Math.max(0, x) : e.gx ?? x + 1; y = e.gy === "+" ? y + 1 : e.gy === "=" ? Math.max(0, y) : e.gy ?? Math.max(0, y);
      const parts = (e.n || []).map(n => this.node(n)).filter(Boolean);
      if (!parts.length) continue;
      const cell = html("div", {}, ...parts);
      cell.style.gridColumn = `${x + 1} / span ${e.gw || 1}`; cell.style.gridRow = `${y + 1} / span ${e.gh || 1}`;
      box.append(cell);
      if (e.q) this.updates.push(() => { cell.hidden = !this.definition.shown(e.q, v => this.value(v)); });
    } };
    add(items);
    return box.childElementCount ? box : null;
  }
  control(v, e = {}) {
    const label = e.l ?? v.l ?? v.n, title = this.hint(v, e.h), locked = this.locked(v) || e.ro, name = label || v.l || v.n;
    if (v.t === "st") return this.curve(v, label);
    if (v.t === "const") return null;
    const field = this.field(v, e, name, locked), check = field.matches("input[type=checkbox]");
    const row = html(check ? "label" : "div", {className:check ? "variable inline" : "variable", title}, ...(check ? [field, label] : [...(label ? [html("span", {textContent:label})] : []), field]));
    this.updates.push(() => { row.classList.toggle("edited", this.values.edited(v)); if (v.q) row.hidden = !this.definition.shown(v.q, w => this.value(w)); });
    return row;
  }
  field(v, e, ariaLabel, locked) {
    const {factor = 1, offset = 0} = v, off = now => locked || now === undefined && !v.wo;
    if (v.t === "k") return this.composite(v, ariaLabel);
    if (v.t === "e" || v.t === "splitEnum") {
      const options = this.definition.options(v), flat = options.flatMap(o => Array.isArray(o[1]) ? o[1] : [o]);
      if (e.f === "checkbox" && flat.length === 2) {
        const box = html("input", {type:"checkbox", ariaLabel, onchange:() => this.edit(v, flat[box.checked ? 1 : 0][1])});
        this.updates.push(() => { const now = this.value(v); box.checked = now === flat[1][1]; box.disabled = off(now); });
        return box;
      }
      const option = ([textContent, value]) => html("option", {value, textContent});
      const other = html("option", {value:"", textContent:say("not read", "nepřečteno", "nicht gelesen")});
      const select = html("select", {ariaLabel, onchange:() => { if (select.value !== "") this.edit(v, +select.value); }}, other,
        ...options.map(o => Array.isArray(o[1]) ? html("optgroup", {label:o[0]}, ...o[1].flatMap(x => Array.isArray(x[1]) ? x[1] : [x]).map(option)) : option(o)));
      this.updates.push(() => {
        const now = this.value(v), listed = [...select.options].some(o => o !== other && +o.value === now && o.value !== "");
        other.hidden = listed; other.textContent = now === undefined ? say("not read", "nepřečteno", "nicht gelesen") : say(`another value (${now})`, `jiná hodnota (${now})`, `anderer Wert (${now})`);
        select.value = listed ? String(now) : ""; select.disabled = off(now);
      });
      return select;
    }
    if (v.t === "splitText") {
      const input = html("input", {type:"text", maxLength:v.c.length, ariaLabel, onchange:() => {
        const bytes = [...input.value].map(c => c.charCodeAt(0) & 255), end = v.termByte ?? v.padByte ?? 0, pad = v.padByte ?? 0;
        v.c.forEach((cv, i) => this.values.set(cv, bytes[i] ?? +(i === bytes.length ? end : pad)));
        this.refresh(); this.changed();
      }});
      this.updates.push(() => {
        const bytes = v.c.map(cv => this.values.byte(cv)), known = !bytes.includes(undefined), end = bytes.indexOf(+(v.termByte ?? 0));
        input.value = known ? String.fromCharCode(...(end < 0 ? bytes : bytes.slice(0, end))) : ""; input.placeholder = known ? "" : "?"; input.disabled = locked || !known && !v.wo;
      });
      return input;
    }
    if (v.t === "splitDateTime") {
      const out = html("output"), unit = {Seconds:1e3, Minutes:6e4, Hours:36e5, Days:864e5}[v.unit] || 1e3;
      this.updates.push(() => { const now = this.value(v), base = Date.parse(v.base); out.textContent = now === undefined ? say("not read", "nepřečteno", "nicht gelesen") : isNaN(base) ? now : new Date(base + now * +(v.factor ?? 1) * unit).toLocaleString(LOCALE); });
      return out;
    }
    const hex = v.t === "x" || v.t === "splitHex", [min, max] = this.values.limits(v);
    const show = now => hex ? now.toString(16).toUpperCase() : now * factor + offset;
    const take = text => {
      let n = hex ? parseInt(text, 16) : Number(text);
      if (text.trim() === "" || isNaN(n)) return this.refresh();
      n = Math.max(min, Math.min(max, n));
      this.edit(v, hex ? n : Math.max(0, Math.round((n - offset) / factor)));
    };
    const input = html("input", hex ? {type:"text", ariaLabel, onchange:() => take(input.value)} : {type:"number", min, max, step:factor, ariaLabel, onchange:() => take(input.value)});
    const slider = !hex && /slider/.test(e.f || "") && !locked ? html("input", {type:"range", min, max, step:factor, tabIndex:-1, ariaLabel, oninput:() => take(slider.value)}) : null;
    this.updates.push(() => {
      const now = this.value(v);
      input.value = now === undefined ? "" : show(now); input.placeholder = now === undefined ? "?" : ""; input.disabled = off(now);
      if (slider) { slider.value = now === undefined ? min : show(now); slider.disabled = off(now); }
    });
    return slider ? html("span", {className:"value"}, slider, input) : input;
  }
  /// One choice sets several other variables
  composite(v, ariaLabel) {
    const options = this.definition.options(v), other = html("option", {value:"", textContent:say("own settings", "vlastní nastavení", "eigene Einstellung")});
    const all = o => o[1].map(([name, value]) => [this.definition.byName.get(name), value]).filter(([w]) => w && w.c);
    const select = html("select", {ariaLabel, onchange:() => { if (select.value !== "") { for (const [w, value] of all(options[select.value])) this.values.put(w, value); this.refresh(); this.changed(); } }},
      other, ...options.map((o, value) => html("option", {value, textContent:o[0]})));
    this.updates.push(() => { const i = options.findIndex(o => all(o).length && all(o).every(([w, value]) => this.value(w) === value)); select.value = i < 0 ? "" : i; });
    return select;
  }
  /// Speed curve: bars that are dragged; it never goes down
  curve(v, label) {
    const n = v.c.length, W = 560, H = 160, max = v.max ?? 255, min = v.min ?? 0, svg = document.createElementNS(NS, "svg");
    svg.setAttribute("viewBox", `0 0 ${W} ${H}`); svg.setAttribute("class", "curve"); svg.setAttribute("preserveAspectRatio", "none");
    const bars = v.c.map((_, i) => { const r = document.createElementNS(NS, "rect"); r.setAttribute("x", i * W / n + 2); r.setAttribute("width", W / n - 4); svg.append(r); return r; });
    let chosen = n - 1;
    const now = () => v.c.map(cv => this.values.byte(cv)), known = () => !now().includes(undefined);
    const set = (i, value) => {
      const to = now(); chosen = i; value = Math.max(min, Math.min(max, Math.round(value)));
      to.forEach((old, k) => { const next = k < i ? Math.min(old, value) : k > i ? Math.max(old, value) : value; if (next !== old) this.values.set(v.c[k], next); });
      this.refresh(); this.changed();
    };
    const drag = e => { const b = svg.getBoundingClientRect(); set(Math.max(0, Math.min(n - 1, Math.floor((e.clientX - b.left) / b.width * n))), (1 - (e.clientY - b.top) / b.height) * max); };
    svg.onpointerdown = e => { if (!known()) return; e.preventDefault(); svg.setPointerCapture(e.pointerId); drag(e); svg.onpointermove = drag; };
    svg.onpointerup = svg.onpointercancel = () => { svg.onpointermove = null; };
    const step = html("input", {type:"number", min:1, max:n, ariaLabel:say("Step", "Stupeň", "Stufe"), onchange:() => { chosen = Math.max(0, Math.min(n - 1, step.value - 1 || 0)); this.refresh(); }});
    const value = html("input", {type:"number", min, max, ariaLabel:say("Value of the step", "Hodnota stupně", "Wert der Stufe"), onchange:() => set(chosen, +value.value)});
    const line = html("button", {type:"button", textContent:say("Make it a straight line", "Vyrovnat do přímky", "Gerade Linie daraus machen"), title:say("Between the first and the last step", "Mezi prvním a posledním stupněm", "Zwischen der ersten und der letzten Stufe"), onclick:() => {
      const [a, b] = [now()[0], now()[n - 1]]; v.c.forEach((cv, i) => this.values.set(cv, Math.round(a + (b - a) * i / (n - 1)))); this.refresh(); this.changed(); }});
    const box = html("div", {className:"speed", title:this.hint(v)}, label ? html("b", {textContent:label}) : "", svg, html("div", {className:"value"}, say("Step", "Stupeň", "Stufe"), step, say("Value", "Hodnota", "Wert"), value, line));
    this.updates.push(() => {
      const to = now(), ready = known();
      bars.forEach((r, i) => { const h = (to[i] ?? 0) / max * H; r.setAttribute("y", H - h); r.setAttribute("height", Math.max(h, 1)); r.classList.toggle("chosen", i === chosen); });
      step.value = chosen + 1; value.value = to[chosen] ?? ""; value.disabled = line.disabled = !ready;
      svg.classList.toggle("unread", !ready); box.classList.toggle("edited", this.values.edited(v));
    });
    return box;
  }
  functions() {
    const rows = this.definition.functionMap(), {columns} = this.definition;
    const cell = v => {
      if (v.t === "const") return html("span", {textContent:v.d ? say("always", "vždy", "immer") : ""});
      const single = width(this.values.maskOf(v, 0)) === 1, title = this.hint(v), f = this.field(v, {f:single ? "checkbox" : ""}, v.l || v.n, this.locked(v));
      f.title = title; this.updates.push(() => f.classList.toggle("edited", this.values.edited(v)));
      return f;
    };
    return html("div", {className:"scrolled"}, html("table", {className:"outputs"},
      html("thead", {}, html("tr", {}, html("th", {textContent:say("Function", "Funkce", "Funktion")}), ...columns.map(c => html("th", {}, html("b", {textContent:c.name}), html("span", {textContent:c.label}))))),
      html("tbody", {}, ...rows.map(r => html("tr", {}, html("th", {textContent:r.name}), ...columns.map(c => html("td", {}, ...(r.cells[c.i] || []).map(cell))))))));
  }
  esu() {
    return html("div", {className:"rules"}, html("p", {textContent:say("Every row says when something is turned on. They are read one by one, the whole table would take long.", "Každý řádek říká, kdy se co zapne. Čtou se po jednom, celá tabulka by trvala dlouho.", "Jede Zeile gibt an, wann etwas eingeschaltet ist. Die Zeilen werden einzeln gelesen, die ganze Tabelle würde lange dauern.")}), ...this.definition.esu.map((row, i) => {
      const text = html("span"), all = row.blocks.flatMap(b => b.items), body = html("div", {className:"rule"});
      const details = html("details", {ontoggle:() => {
        if (!details.open || body.childElementCount) return;
        body.append(html("button", {type:"button", className:"ctl", textContent:say("Read the row", "Přečíst řádek", "Zeile lesen"), onclick:() => this.read(this.definition.cvs(all))}),
          ...row.blocks.filter(b => b.items.length).map(b => html("fieldset", {}, html("legend", {textContent:b.name}), ...b.items.map(v => this.control(v, b.name === say("When", "Kdy", "Wann") ? {} : {f:"checkbox"})))));
        this.refresh();
      }}, html("summary", {}, html("b", {textContent:say(`Row ${i + 1}`, `Řádek ${i + 1}`, `Zeile ${i + 1}`)}), " ", text), body);
      this.updates.push(() => {
        const set = b => b.items.filter(v => this.value(v)), [when, ...what] = row.blocks;
        const known = this.definition.cvs(all).every(cv => this.values.byte(cv) !== undefined);
        const conditions = set(when).map(v => { const n = this.value(v), word = v.choices[n]?.[0]; return [ON, OFF].includes(word) ? (n === 1 ? v.l : `${say("without", "bez", "ohne")} ${v.l}`) : (word || "").toLowerCase(); });
        const result = what.flatMap(set).map(v => v.l);
        text.textContent = !known && !conditions.length && !result.length ? say("not read", "nepřečteno", "nicht gelesen") : result.length ? `${conditions.join(", ") || say("always", "vždy", "immer")} → ${result.join(", ")}` : conditions.length ? `${conditions.join(", ")} → ${say("nothing", "nic", "nichts")}` : say("empty", "prázdný", "leer");
        details.classList.toggle("edited", all.some(v => this.values.edited(v)));
      });
      return details;
    }));
  }
  /// Everything that is on no page
  list(variables) {
    const LIMIT = 80, box = html("div", {className:"column"}), more = html("p");
    const show = () => {
      const words = find.value.toLowerCase(), found = variables.filter(v => `${v.l || ""} ${v.n} CV${v.c[0]}`.toLowerCase().includes(words));
      this.updates = []; box.replaceChildren(...found.slice(0, LIMIT).map(v => this.control(v)).filter(Boolean));
      more.textContent = found.length > LIMIT ? say(`${LIMIT} of ${found.length} shown, find the rest by searching.`, `Zobrazeno ${LIMIT} z ${found.length}, zbytek najdete hledáním.`, `${LIMIT} von ${found.length} angezeigt, den Rest finden Sie über die Suche.`) : found.length ? "" : say("There is nothing like that.", "Nic takového tu není.", "Nichts gefunden.");
      this.refresh();
    };
    const find = html("input", {type:"search", placeholder:say("Search by the name or CV number", "Hledat podle názvu nebo čísla CV", "Nach Name oder CV-Nummer suchen"), ariaLabel:say("Search the settings", "Hledat nastavení", "Einstellungen durchsuchen"), oninput:show});
    show();
    return html("div", {className:"page"}, find, box, more);
  }
}

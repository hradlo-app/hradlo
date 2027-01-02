"use strict";
// Editing of the layout plan and locomotives. Works on a copy that is saved as a whole.

const GRID = 10, SNAP = 14;
/// So near the end of a track is joined to a leg of a switch, as in routes.rs
const MEET = 6;
const HINTS = {
  select: say("Click a track, switch, signal or label. Drag to move it. The key R turns a track, a switch or a signal. Drag an empty place to move the plan, or to select more things with the key Shift.", "Klikněte na kolej, výhybku, návěstidlo nebo text. Tažením je posunete. Klávesa R otočí kolej, výhybku nebo návěstidlo. Tažením za prázdné místo posunete plán, s klávesou Shift vyberete více položek.", "Klicken Sie auf ein Gleis, eine Weiche, ein Signal oder eine Beschriftung. Zum Verschieben ziehen. Die Taste R dreht ein Gleis, eine Weiche oder ein Signal. Ziehen Sie eine leere Stelle, um den Plan zu verschieben, oder mit der Umschalttaste, um Mehreres auszuwählen."),
  area: say("Drag a rectangle over everything that you want to move together, such as a whole station.", "Táhněte obdélník přes všechno, co chcete přesunout najednou, třeba celou stanici.", "Ziehen Sie ein Rechteck über alles, was Sie zusammen verschieben wollen, zum Beispiel einen ganzen Bahnhof."),
  track: say("Click to draw a track point by point. Its end catches on switches and other tracks, with the key Alt it does not. Finish it by a double click or Enter, cancel it by Esc. Then you can draw another one.", "Klikáním kreslete kolej bod po bodu. Konec se přichytí k výhybce i k jiné koleji, s klávesou Alt ne. Kolej dokončíte dvojklikem nebo klávesou Enter, zrušíte Esc. Potom můžete kreslit další.", "Zeichnen Sie das Gleis mit Klicks Punkt für Punkt. Das Ende rastet an Weichen und anderen Gleisen ein, mit der Taste Alt nicht. Doppelklick oder Enter beendet es, Esc bricht ab. Danach können Sie das nächste zeichnen."),
  switch: say("Click the place on the plan for the switch.", "Klikněte do plánku, kam výhybku umístit.", "Klicken Sie auf die Stelle im Gleisplan für die Weiche."),
  label: say("Click the place on the plan for the text.", "Klikněte do plánku, kam napsat text.", "Klicken Sie auf die Stelle im Gleisplan für den Text."),
  structure: say("Click the place of a platform or a bridge. Then drag its ends. The key R turns it.", "Klikněte na místo nástupiště nebo mostu. Potom přetáhněte jeho konce. Klávesa R ho otočí.", "Klicken Sie auf die Stelle des Bahnsteigs oder der Brücke. Ziehen Sie danach die Enden. Die Taste R dreht."),
  crossing: say("Click the track where the road crosses it. Then drag the ends of the road. The key R turns it.", "Klikněte na kolej, kde ji kříží silnice. Potom přetáhněte konce silnice. Klávesa R ji otočí.", "Klicken Sie auf das Gleis, wo die Straße es kreuzt. Ziehen Sie danach die Enden der Straße. Die Taste R dreht sie."),
  arrow: say("Click the line where the arrow with the direction of the ride belongs. The key R moves it to the other side of the track.", "Klikněte na trať, kam patří šipka se směrem jízdy. Klávesa R ji přesune na druhou stranu koleje.", "Klicken Sie auf die Strecke, zu der der Pfeil mit der Fahrtrichtung gehört. Die Taste R setzt ihn auf die andere Seite des Gleises."),
  turntable: say("Click the middle of the turntable or traverser. Then draw the tracks up to its edge.", "Klikněte do středu točny nebo přesuvny. Potom k jejímu okraji dokreslete koleje.", "Klicken Sie auf die Mitte der Drehscheibe oder Schiebebühne. Zeichnen Sie danach die Gleise bis zu ihrem Rand."),
  signal: say("Click the track where the signal belongs.", "Klikněte na kolej, kam návěstidlo umístit.", "Klicken Sie auf das Gleis, zu dem das Signal gehört."),
  distant: say("Click the track in front of the main signal. The key R turns the distant signal for the other direction.", "Klikněte na kolej před hlavním návěstidlem. Klávesa R otočí předvěst pro opačný směr.", "Klicken Sie auf das Gleis vor dem Hauptsignal. Die Taste R dreht das Vorsignal für die Gegenrichtung.")
};

function field(label, value, onChange, attrs = {}) {
  const e = html("input", {value:value ?? "", autocomplete:"off", ...attrs});
  if (onChange) e.onchange = () => onChange(e.value.trim());
  return [html("label", {}, label, e), e];
}

const gapOf = (a, b) => Math.hypot(a[0] - b[0], a[1] - b[1]);
/// Ends of the three legs of a switch symbol, the same as in routes.rs
function legEnds({x, y, right, down, slanted}) {
  const sx = right ? 1 : -1, sy = down ? 1 : -1;
  return slanted ? [[x - 10 * sx, y + 20 * sy], [x + 10 * sx, y - 20 * sy], [x + 12 * sx, y]] : [[x - 12 * sx, y], [x + 12 * sx, y], [x + 10 * sx, y + 20 * sy]];
}
/// The nearest place to the point on a straight piece of a track
function nearestOn([x, y], a, b) {
  const dx = b[0] - a[0], dy = b[1] - a[1], t = Math.max(0, Math.min(1, ((x - a[0]) * dx + (y - a[1]) * dy) / (dx * dx + dy * dy || 1)));
  return [a[0] + t * dx, a[1] + t * dy];
}
/// How well each leg fits the direction from `q` to `e`: 1 = the same direction, 0 = square to it
const fitOf = (center, legs, q, e) => legs.map(l => ((l[0] - center[0]) * (e[0] - q[0]) + (l[1] - center[1]) * (e[1] - q[1])) / gapOf(l, center) / gapOf(e, q));
/// Is the piece of a track nearly horizontal or vertical, but not quite? That is never wanted, only
/// tracks to a turntable lead in any direction.
function crooked(p, a, b) {
  const [short, long] = [Math.abs(a[0] - b[0]), Math.abs(a[1] - b[1])].sort((x, y) => x - y);
  return short > .5 && short < .36 * long && !(p.turntables || []).some(t => [a, b].some(e => Math.abs(gapOf(e, [t.x, t.y]) - t.radius) < SNAP));
}
/// The point `b` moved so that the piece from `a` to it is straight
const straight = (a, b) => Math.abs(a[0] - b[0]) > Math.abs(a[1] - b[1]) ? [b[0], a[1]] : [a[0], b[1]];
/// Ends of those legs of switches where neither a track nor another switch follows. Routes do not
/// go over such a switch. `except` = a line that does not count, because it is being dragged.
function freeLegs(p, except) {
  const lines = p.sections.flatMap(u => u.lines).filter(c => c !== except);
  const all = p.switches.flatMap(v => v.symbols.map(m => [[m.x, m.y], legEnds(m)]));
  return all.flatMap(([center, legs], i) => {
    const taken = new Set();
    // every track that leaves the middle of the switch belongs to the leg with the nearest direction
    for (const c of lines) c.slice(1).forEach((b, k) => {
      const a = c[k], q = nearestOn(center, a, b);
      if (gapOf(q, center) > 12) return;
      for (const e of [a, b].filter(e => gapOf(e, q) > MEET)) {
        const fit = fitOf(center, legs, q, e), best = Math.max(...fit);
        if (best > .3) taken.add(fit.indexOf(best));
      }
    });
    return legs.filter((l, k) => !taken.has(k) && !lines.some(c => gapOf(c[0], l) <= MEET || gapOf(c[c.length - 1], l) <= MEET)
      && !all.some(([, others], j) => j !== i && others.some(o => gapOf(o, l) <= MEET)));
  });
}

/// Things of the plan that lie over each other and do not belong so: where it is and what to tell
/// the user. A switch on a track, joined tracks and tracks that cross are fine.
function collisions(p) {
  const found = new Map();
  const pieces = p.sections.flatMap((u, i) => u.lines.flatMap((c, l) => c.slice(1).map((b, k) => ({key:`${i}.${l}.${k}`, a:c[k], b})))).filter(t => gapOf(t.a, t.b));
  const symbols = p.switches.flatMap((v, i) => v.symbols.map((m, z) => ({key:`w${i}.${z}`, name:switchName(v), at:[m.x, m.y], legs:legEnds(m)})));
  const signals = p.signals.map((n, i) => ({key:`s${i}`, name:n.name, at:[n.x, n.y], left:n.left})).concat((p.distant_signals || []).map((d, i) => ({key:`d${i}`, name:say("Distant signal", "Předvěst", "Vorsignal"), at:[d.x, d.y], left:d.left})));
  const same = (a, b) => found.set(`${a.key} ${b.key}`, say(`${a.name} and ${b.name} would lie at the same place.`, `${a.name} a ${b.name} by ležely na stejném místě.`, `${a.name} und ${b.name} würden an derselben Stelle liegen.`));
  // does the piece lead over the middle part of the leg?
  const over = ({a, b}, c, d) => {
    const r = [b[0] - a[0], b[1] - a[1]], s = [d[0] - c[0], d[1] - c[1]], q = [c[0] - a[0], c[1] - a[1]], det = r[0] * s[1] - r[1] * s[0];
    const t = (q[0] * s[1] - q[1] * s[0]) / det, u = (q[0] * r[1] - q[1] * r[0]) / det;
    return Math.abs(det) > 1e-6 && t >= 0 && t <= 1 && u > .2 && u < .8;
  };
  symbols.forEach((s, i) => {
    for (const t of pieces) {
      const q = nearestOn(s.at, t.a, t.b);
      const across = gapOf(q, s.at) < 8 ? [t.a, t.b].some(e => gapOf(e, q) > MEET && Math.max(...fitOf(s.at, s.legs, q, e)) < .8) : s.legs.some(l => over(t, s.at, l));
      if (across) found.set(`${s.key} ${t.key}`, say(`${s.name} and the track do not fit together. A track can lead only in the direction of the legs of a switch.`, `${s.name} a kolej k sobě nesedí. Kolej může vést jen ve směru větví výhybky.`, `${s.name} und das Gleis passen nicht zusammen. Ein Gleis kann nur in Richtung der Weichenstränge führen.`));
    }
    for (const o of symbols.slice(0, i)) if (gapOf(o.at, s.at) < 12) same(o, s);
    for (const n of signals) if (gapOf(n.at, s.at) < 8) same(s, n);
    for (const t of p.turntables || []) if (gapOf([t.x, t.y], s.at) < t.radius && t.travel == null) same(s, {key:`t${t.name}`, name:t.name});
  });
  signals.forEach((n, i) => { for (const o of signals.slice(0, i)) if (o.left === n.left && gapOf(o.at, n.at) < 8) same(o, n); });
  pieces.forEach((t, i) => {
    if (crooked(p, t.a, t.b)) found.set(`crooked ${t.key}`, say("The track would be crooked. It can be horizontal, vertical or more slanted.", "Kolej by vedla nakřivo. Může být vodorovná, svislá nebo víc šikmá.", "Das Gleis wäre schief. Es kann waagerecht, senkrecht oder stärker geneigt sein."));
    const long = gapOf(t.a, t.b), d = [(t.b[0] - t.a[0]) / long, (t.b[1] - t.a[1]) / long];
    for (const o of pieces.slice(0, i)) {
      // both ends seen along the first piece and beside it
      const [x, y] = [o.a, o.b].map(e => [(e[0] - t.a[0]) * d[0] + (e[1] - t.a[1]) * d[1], Math.abs((e[0] - t.a[0]) * d[1] - (e[1] - t.a[1]) * d[0])]);
      if (Math.max(x[1], y[1]) < 4 && Math.min(long, Math.max(x[0], y[0])) - Math.max(0, Math.min(x[0], y[0])) > SNAP)
        found.set(`${o.key} ${t.key}`, say("Another track already lies here. Tracks can only join or cross.", "Tady už leží jiná kolej. Koleje na sebe můžou jen navazovat nebo se křížit.", "Hier liegt schon ein anderes Gleis. Gleise können sich nur anschließen oder kreuzen."));
    }
  });
  return found;
}
/// What the change has newly put over something else, null = nothing. What has been there before
/// must not stop the user from other changes.
function newCollision(before, after) {
  for (const [key, text] of collisions(after)) if (!before.has(key)) return text;
  return null;
}

/// Numbers of the sensors of the section in which a switch lies: the one whose track leads over it, or
/// else the one at its points. `sensors_under` in routes.rs does the same.
const sensorsUnder = (p, v) => [...new Set(v.symbols.flatMap(m => {
  const center = [m.x, m.y], legs = legEnds(m), found = [];
  for (const u of p.sections.filter(u => u.sensor)) {
    const covers = legs.map(() => false);
    for (const c of u.lines) {
      c.slice(1).forEach((b, k) => {
        const q = nearestOn(center, c[k], b);
        if (gapOf(center, q) <= 2 * MEET) for (const e of [c[k], b]) if (gapOf(e, q) > MEET) {
          const fits = fitOf(center, legs, q, e), best = Math.max(...fits);
          if (best > .3) covers[fits.lastIndexOf(best)] = true;
        }
      });
      for (const e of [c[0], c[c.length - 1]]) legs.forEach((l, i) => { if (gapOf(e, l) <= MEET) covers[i] = true; });
    }
    if (covers.includes(true)) found.push({sensor:u.sensor, points:covers[0], over:covers[0] && (covers[1] || covers[2])});
  }
  const best = [found.filter(f => f.over), found.filter(f => f.points), found.slice(0, 1)].find(l => l.length) || [];
  return best.map(f => f.sensor);
}))];
/// The sensors that keep a switch from moving under a train follow the tracks under it: a track may get
/// its number later, and both can be moved. A list written by the user stays, only an empty one does not.
function fitSensors(before, p) {
  const same = (a, b) => a.length === b.length && a.every(s => b.includes(s));
  for (const v of p.switches) {
    const old = before.switches.find(o => o.address === v.address), under = sensorsUnder(p, v);
    const own = old && same(old.sensors, v.sensors) && same(old.sensors, sensorsUnder(before, old));
    if ((own || !v.sensors.length) && !same(v.sensors, under)) v.sensors = under;
  }
}

const newSwitch = (p, symbol) => {
  const n = p.switches.length + 1;
  return {address:freeAddress(p, p.switches), name:say(`Switch ${n}`, `Výhybka ${n}`, `Weiche ${n}`), symbols:[symbol], sensors:[], inverted:false};
};
/// Divides the tracks that lead through the middle of a new switch: a train waiting on one side must not
/// hold the switch and the other side too. Both parts keep the number of the sensor, and with the same
/// number they are still one section for the trains. The longer one stays in its place in the list with
/// the name, the other one is added at the end. Says how many tracks it has divided.
function divideTracks(p, {x, y}) {
  const long = c => c.slice(1).reduce((s, b, k) => s + gapOf(c[k], b), 0), all = ls => ls.reduce((s, c) => s + long(c), 0);
  const meet = (c, d) => [[c, d], [d, c]].some(([c, d]) => [c[0], c[c.length - 1]].some(e => d.slice(1).some((b, k) => gapOf(nearestOn(e, d[k], b), e) <= MEET)));
  const before = p.sections.flatMap(u => u.lines.map(c => [u, c])), parts = [];
  const isLoose = (u, e) => !before.some(([o, c]) => o !== u && c.slice(1).some((b, k) => gapOf(nearestOn(e, c[k], b), e) <= MEET));
  for (const u of p.sections) for (const line of u.lines) {
    const k = line.slice(1).findIndex((b, k) => gapOf(nearestOn([x, y], line[k], b), [x, y]) <= MEET);
    if (k < 0) continue;
    const q = nearestOn([x, y], line[k], line[k + 1]), away = c => c.filter(e => gapOf(e, q) > .5);
    const one = [...away(line.slice(0, k + 1)), q], two = [q, ...away(line.slice(k + 1))];
    // at the very end of a track there is nothing to divide
    if (Math.min(long(one), long(two)) < 2 * SNAP) continue;
    // the other lines of the track belong to the part they are joined to
    const rest = u.lines.filter(c => c !== line), side = [two];
    for (const c of side) for (const d of rest) if (!side.includes(d) && meet(c, d)) side.push(d);
    if (side.some(c => c !== two && meet(c, one) && !meet(c, [q, q]))) continue;
    const halves = [[one, ...rest.filter(c => !side.includes(c))], side].sort((a, b) => all(b) - all(a));
    // a buffer stop is only at the part with a free end, the length is divided as the track is drawn
    const free = halves.map(ls => u.dead_end && ls.some(c => [c[0], c[c.length - 1]].some(e => gapOf(e, q) > MEET && isLoose(u, e))));
    const share = Math.round(u.length * long(halves[1][0]) / (long(one) + long(two))), lengths = u.length > 1 ? [u.length - share, share].map(l => Math.max(1, l)) : [u.length, null];
    const [first, second] = halves.map((lines, i) => ({...u, lines, dead_end:u.dead_end && (free[i] || !free.includes(true)), length:lengths[i]}));
    Object.assign(u, first);
    parts.push({...second, name:""});
    break;
  }
  p.sections.push(...parts);
  return parts.length;
}
/// The first address after the others of the same kind that nothing in the plan has
/// A number that no section, turntable or contact has
function freeSensor({sections, switches, turntables = []}) {
  const all = [...sections, ...turntables].map(u => u.sensor || 0).concat(switches.flatMap(v => v.feedback ? [v.feedback.straight || 0, v.feedback.diverging || 0] : []));
  return Math.min(4096, Math.max(0, ...all) + 1);
}
function freeAddress({switches, lights, signals, turntables = [], distant_signals = []}, others) {
  const max = Math.max(0, ...others.filter(v => !v.undriven).map(v => v.address));
  const used = new Set([...switches, ...lights].map(v => v.address).concat([...signals, ...distant_signals].flatMap(commandsOf).flatMap(outputsOf).concat(turntables.filter(t => !t.dcc_ex).flatMap(t => [t.half_turn, ...t.tracks.flatMap(k => [k.command, k.other_end])])).filter(Boolean).map(c => c[0])));
  let a = max < 1016 ? max + 1 : 1;
  while (used.has(a)) a++;
  return a;
}

/// Number of a switch without a drive, above the addresses of outputs; the range is in plan.rs
function freeUndriven({switches}) {
  let n = 3001;
  while (switches.some(v => v.address === n)) n++;
  return n;
}

class Editor {
  constructor() {
    start = startTrack = null;
    this.p = JSON.parse(JSON.stringify(plan));
    this.p.signals = drawnSignals(this.p);
    this.undoStack = []; this.redoStack = [];
    this.tool = "select"; this.sel = this.group = null; this.drawing = null; this.learning = null;
    this.mistakes = []; this.checked = null; this.at = null; this.table = false;
    /// A switch or a track is being chosen on the plan for a condition of a route, see routetable.js
    this.picking = false;
    this.view = bounds(this.p, 90);
    document.body.classList.add("editing");
    $("#tools").hidden = $("#properties").hidden = false;
    this.buttons = {};
    const n = (id, label) => this.buttons[id] = html("button", {textContent:label, onclick:() => this.setTool(id)});
    const b = (id, label, f, tr = "") => this.buttons[id] = html("button", {textContent:label, className:tr, onclick:f});
    // the same arrow for both, the way forward is turned round
    const arrow = (id, name, key, f) => {
      const title = `${name} (${/Mac|iP/.test(navigator.platform) ? "Cmd" : say("Ctrl", "Ctrl", "Strg")}+${key})`;
      this.buttons[id] = iconButton("undo", title, f);
      if (id === "redo") this.buttons[id].firstChild.classList.add("reverse");
      return this.buttons[id];
    };
    $("#tools").replaceChildren(
      n("select", say("Select and move", "Vybrat a posunout", "Auswählen und verschieben")), this.buttons.area = iconButton("area", say("Select more things (Shift and drag)", "Vybrat více položek (Shift a tažení)", "Mehreres auswählen (Umschalt und Ziehen)"), () => this.setTool("area")), n("track", say("+ Track", "+ Kolej", "+ Gleis")), n("switch", say("+ Switch", "+ Výhybka", "+ Weiche")), n("signal", say("+ Signal", "+ Návěstidlo", "+ Signal")), n("distant", say("+ Distant signal", "+ Předvěst", "+ Vorsignal")), n("turntable", say("+ Turntable", "+ Točna", "+ Drehscheibe")), n("structure", say("+ Platform", "+ Nástupiště", "+ Bahnsteig")), n("arrow", say("+ Arrow", "+ Šipka", "+ Pfeil")), n("crossing", say("+ Crossing", "+ Přejezd", "+ Bahnübergang")), n("label", say("+ Label", "+ Text", "+ Beschriftung")),
      arrow("undo", say("Undo", "Zpět", "Rückgängig"), "Z", () => this.step(this.undoStack, this.redoStack)), arrow("redo", say("Redo", "Znovu", "Wiederholen"), say("Shift+Z", "Shift+Z", "Umschalt+Z"), () => this.step(this.redoStack, this.undoStack)),
      html("span", {className:"spacer"}),
      b("routes", say("Train routes", "Jízdní cesty", "Fahrstraßen"), () => this.showTable(!this.table)),
      b("check", say("Check of the plan", "Kontrola plánu", "Prüfung des Gleisplans"), () => { this.setTool("select"); this.at = this.sel = null; this.render(); }),
      b("discard", say("Discard changes", "Zahodit změny", "Änderungen verwerfen"), () => this.leave()), b("save", say("Save plan", "Uložit plán", "Gleisplan speichern"), () => this.save(), "primary"));
    this.render();
  }

  // --- state and history
  change(f) {
    const before = JSON.stringify(this.p);
    this.undoStack.push(before);
    if (this.undoStack.length > 100) this.undoStack.shift();
    this.redoStack = [];
    f(this.p);
    fitSensors(JSON.parse(before), this.p);
    keepDecisions(JSON.parse(before), this.p);
    if (!this.p.signals.length) this.p.by_sections = true;
    this.render();
  }
  /// The same for something new on the plan: refuses it where it would lie over something else.
  /// `then` = what follows from it, without another check
  place(f, then) {
    const after = copy(this.p);
    f(after);
    const wrong = newCollision(collisions(this.p), after);
    if (wrong) toast(wrong); else this.change(p => { f(p); if (then) then(p); });
    return !wrong;
  }
  /// Would the track being drawn lie over something else with this point?
  drawnOver(b) {
    if (!this.drawing) return null;
    return newCollision(collisions(this.p), {...this.p, sections:[...this.p.sections, {lines:[this.extended(b)]}]});
  }
  /// Is there a switch or another track than `except` at the point?
  touches(q, except) {
    return this.p.switches.some(v => v.symbols.some(m => [[m.x, m.y], ...legEnds(m)].some(l => gapOf(l, q) <= MEET)))
      || this.p.sections.some(u => u.lines.some(c => c !== except && c.slice(1).some((b, k) => gapOf(nearestOn(q, c[k], b), q) <= MEET)));
  }
  /// The track being drawn with one more point. A nearly straight piece becomes straight: the new point
  /// gives way, or the last one if the new one has caught on something.
  extended(b) {
    const c = [...this.drawing], i = c.length - 1, q = c[i];
    if (!q || !crooked(this.p, q, b)) return [...c, b];
    if (!this.caught) return [...c, straight(q, b)];
    const s = straight(b, q);
    if (!this.touches(q) && !(i && crooked(this.p, c[i - 1], s))) c[i] = s;
    return [...c, b];
  }
  /// The same for a point `i` of a finished track, moved to `b`; `now` = the track as it is in the plan
  bent(line, i, b, now) {
    const c = copy(line), beside = [i - 1, i + 1].filter(k => c[k]);
    if (!this.caught) for (const k of beside) if (crooked(this.p, c[k], b)) b = straight(c[k], b);
    c[i] = b;
    if (this.caught) for (const k of beside.filter(k => crooked(this.p, c[k], b))) {
      const s = straight(b, c[k]), next = c[2 * k - i];
      if (!this.touches(line[k], now) && !(next && crooked(this.p, next, s))) c[k] = s;
    }
    return c;
  }
  step(z, to) {
    if (!z.length) return;
    to.push(JSON.stringify(this.p));
    this.p = JSON.parse(z.pop());
    this.sel = this.group = this.drawing = this.learning = null;
    this.render();
  }
  setTool(n) {
    this.finish();
    this.tool = n; this.addTo = this.at = this.group = null; this.table = this.picking = false;
    if (n !== "select") this.sel = null;
    this.render();
  }
  leave() {
    if (this.undoStack.length && !this.confirmed) {
      this.confirmed = true;
      this.buttons.discard.textContent = say("Really discard?", "Opravdu zahodit?", "Wirklich verwerfen?");
      this.buttons.discard.classList.add("danger");
      return;
    }
    this.close();
    loadPlan();
  }
  close() {
    editor = null;
    document.body.classList.remove("editing");
    $("#plan").classList.remove("drawing");
    $("#tools").hidden = $("#properties").hidden = true;
    renderRouteTable();
  }
  /// The table of routes instead of the form, until something on the plan is selected
  showTable(open) { this.setTool("select"); this.table = open; this.render(); }
  async save() {
    await this.finish();
    const error = await savePlan(this.p);
    if (error) return toast(say("Not saved: ", "Neuloženo: ", "Nicht gespeichert: ") + error);
    this.close();
    refresh();
    toast(say("The plan is saved.", "Plán je uložený.", "Der Gleisplan ist gespeichert."));
  }
  isSelected(g) {
    const {list, i, z} = g.dataset;
    if (this.group) return !!list && keysOf(this.p, {list, i, z}).every(k => this.group.has(k));
    return !!this.sel && list === this.sel.list && +i === this.sel.i;
  }
  get selected() { return this.sel && this.p[this.sel.list][this.sel.i]; }

  // --- drawing
  render() {
    if (this.sel || this.group && !this.group.size) this.group = null;
    if (this.sel || this.group) this.table = false;
    this.grow(); this.drawCanvas(); this.showProperties(); renderRouteTable(); if (state) refresh(); this.check();
  }
  /// "Whole plan" has to show also what was drawn beside the plan
  grow() {
    const [x, y, w, h] = this.view, [px, py, pw, ph] = bounds(this.p, 90), left = Math.min(x, px), top = Math.min(y, py);
    const view = [left, top, Math.max(x + w, px + pw) - left, Math.max(y + h, py + ph) - top];
    if (view.every((v, i) => v === this.view[i])) return;
    growView(this.view = view);
  }
  /// Asks the program what keeps trains from riding on the plan as it is drawn now
  check() {
    clearTimeout(this.checking);
    this.checking = setTimeout(() => this.findMistakes(), 200);
  }
  /// Is the list of mistakes up to date now? Not when the plan has changed before the answer came.
  async findMistakes() {
    const plan = JSON.stringify(this.p);
    if (editor !== this) return false;
    if (plan === this.checked) return true;
    const o = await fetch("/mistakes", {method:"POST", headers:{"X-Hradlo-Panel":"1"}, body:plan}).catch(() => null), answer = o && await o.text();
    if (editor !== this || !o || plan !== JSON.stringify(this.p)) return false;
    this.checked = plan;
    this.mistakes = o.ok ? JSON.parse(answer) : [{text:answer}];
    this.showMistakes();
    return true;
  }
  /// Puts a symbol of a switch on the plan and divides the track under it
  placeSwitch(f, symbol) {
    let divided = 0;
    const placed = this.place(f, p => divided = divideTracks(p, symbol));
    if (divided) toast(say("The track is divided at the switch. Check the numbers of the sensors.", "Kolej je ve výhybce rozdělená. Zkontrolujte čísla snímačů.", "Das Gleis ist an der Weiche geteilt. Prüfen Sie die Meldernummern."));
    return placed;
  }
  /// Adds switches where the track that was just drawn or moved branches: its end lies in the middle of
  /// another one. Sections that only follow each other need none. `isNew` = is this place on the new track?
  async addSwitches(isNew) {
    if (!await this.findMistakes()) return;
    const before = collisions(this.p), names = [], symbols = [];
    let after = this.p;
    for (const {repair, at} of this.mistakes) if (repair && repair.add_switch && isNew(at)) {
      const next = copy(after), v = newSwitch(next, repair.add_switch);
      next.switches.push(v);
      if (!newCollision(before, next)) { after = next; names.push(v.name); symbols.push(repair.add_switch); }
    }
    if (!names.length) return;
    this.takeField();
    let divided = 0;
    this.change(p => { p.switches = after.switches; for (const s of symbols) divided += divideTracks(p, s); });
    const more = names.length > 1;
    toast(divided ? say(`Added: ${names.join(", ")}. The track is divided there. Set the ${more ? "addresses" : "address"} and check the sensors.`, `Přidáno: ${names.join(", ")}. Kolej je tam rozdělená. Nastavte ${more ? "adresy" : "adresu"} a zkontrolujte snímače.`, `Eingesetzt: ${names.join(", ")}. Das Gleis ist dort geteilt. Stellen Sie die ${more ? "Adressen" : "Adresse"} ein und prüfen Sie die Melder.`)
      : say(`Added: ${names.join(", ")}. Set the ${more ? "addresses" : "address"}.`, `Přidáno: ${names.join(", ")}. Nastavte ${more ? "adresy" : "adresu"}.`, `Eingesetzt: ${names.join(", ")}. Stellen Sie die ${more ? "Adressen" : "Adresse"} ein.`));
  }
  /// The list of mistakes: all of them, or only those of the selected thing and a way to the next one
  showMistakes() {
    const all = this.mistakes, list = this.mistakeList, name = say("Check of the plan", "Kontrola plánu", "Prüfung des Gleisplans");
    this.buttons.check.textContent = all.length ? `${name}: ${all.length}` : name;
    this.buttons.check.classList.toggle("wrong", all.length > 0);
    if (!list) return;
    // what is written in the form counts first; without `onmousedown` the form would change before the click
    const button = (textContent, f, attrs) => html("button", {type:"button", textContent, onmousedown:e => e.preventDefault(), onclick:() => { this.takeField(); f(); }, ...attrs});
    const row = m => html("li", {}, button(capital(m.text), () => this.goTo(m), {className:"plain", disabled:!m.at}), ...this.repairs(m).map(([text, f]) => button(text, () => { this.at = null; f(); })));
    if (this.sel) {
      const own = all.filter(m => m.item && m.item[0] === this.sel.list && m.item[1] === this.sel.i);
      list.replaceChildren(...(own.length ? [html("ul", {}, ...own.map(row))] : []),
        ...(all.length > own.length ? [button(say("Next mistake", "Další chyba", "Nächster Fehler"), () => this.nextMistake())] : []));
      return;
    }
    const shown = this.showAll ? all : all.slice(0, 8), empty = !this.p.sections.length;
    list.replaceChildren(...(all.length ? [html("h4", {textContent:say("What trains need", "Co chybí k jízdě vlaků", "Was für Zugfahrten fehlt")}), html("ul", {}, ...shown.map(row))]
      : empty ? [] : [html("p", {textContent:say("The check has found no mistakes.", "Kontrola nenašla žádnou chybu.", "Die Prüfung hat keine Fehler gefunden.")})]),
      ...(shown.length < all.length ? [button(say(`Show ${all.length - shown.length} more`, `Ukázat další (${all.length - shown.length})`, `${all.length - shown.length} weitere zeigen`), () => { this.showAll = true; this.showMistakes(); })] : []));
  }
  nextMistake() {
    const own = m => !!m.item && !!this.sel && m.item[0] === this.sel.list && m.item[1] === this.sel.i, last = this.mistakes.reduce((a, m, i) => own(m) ? i : a, -1);
    const next = [...this.mistakes.slice(last + 1), ...this.mistakes].find(m => m.at && !own(m));
    if (next) return this.goTo(next);
    this.sel = this.at = null;
    this.render();
  }
  /// Shows the place of a mistake and selects what has to be changed
  goTo(m) {
    this.setTool("select");
    this.at = m.at;
    this.sel = m.item ? {list:m.item[0], i:m.item[1], z:0} : null;
    if (!this.selected) this.sel = null;
    this.render();
    showPlace(m.at);
    if (this.sel && this.sel.list === "sections" && this.selected.sensor === null) $("#sensorNumber").focus();
  }
  /// What the editor can do about a mistake by itself: names of buttons and what they do
  repairs({repair, item}) {
    if (!repair) return [];
    if (repair === "dead_end") return [[say("It is a dead end", "Je to kusá kolej", "Es ist ein Stumpfgleis"), () => this.change(p => p.sections[item[1]].dead_end = true)]];
    if (repair.forget_routes) return [[say("Forget it", "Zapomenout", "Vergessen"), () => this.change(p => p.route_table.decisions = p.route_table.decisions.filter((_, i) => !repair.forget_routes.includes(i)))]];
    if (repair.turn) return [[say("Turn it", "Otočit ji", "Drehen"), () => this.place(p => p.switches[item[1]].symbols[repair.turn[0]] = repair.turn[1])]];
    return [[say("Add a switch", "Přidat výhybku", "Weiche einsetzen"), () => this.addSwitch(repair.add_switch)]];
  }
  /// Takes over a field of the form that somebody has just filled in
  takeField() { if ($("#properties").contains(document.activeElement)) document.activeElement.blur(); }
  addSwitch(symbol) {
    if (this.placeSwitch(p => p.switches.push(newSwitch(p, symbol)), symbol)) this.select("switches", this.p.switches.length - 1);
  }
  drawCanvas() {
    const s = draw(this.p, this.view);
    for (const id of Object.keys(HINTS)) setPressed(this.buttons[id], this.tool === id);
    this.buttons.undo.disabled = !this.undoStack.length; this.buttons.redo.disabled = !this.redoStack.length;
    $("#plan").classList.toggle("drawing", this.tool !== "select");
    s.querySelectorAll("text[data-list]").forEach(t => t.classList.toggle("selected", this.isSelected(t)));
    if (this.tool === "select" && this.sel && this.selected.lines) this.selected.lines.forEach((c, ci) => c.forEach(([x, y], bi) =>
      svg("circle", {cx:x, cy:y, r:7, class:"handle", "data-c":ci, "data-b":bi}, s)));
    if (this.group) for (const c of partsOf(this.p, this.group)) svg("path", {d:linesPath([c]), class:"picked"}, s);
    for (const [x, y] of freeLegs(this.p)) svg("circle", {cx:x, cy:y, r:5, class:"loose"}, s);
    if (this.at) svg("circle", {cx:this.at[0], cy:this.at[1], r:16, class:"loose"}, s);
    this.preview = svg("path", {class:"sketch", d:this.drawing ? linesPath([this.drawing]) : ""}, s);
    this.mark = svg("circle", {r:9, class:"caught", display:"none"}, s);
    s.onpointerdown = e => this.down(e);
    s.onpointermove = e => this.move(e);
    s.onpointerup = s.onpointercancel = () => this.up();
    s.ondblclick = () => { if (this.drawing && !this.pressed.wrong) this.finish(); };
  }
  /// `line` and `i` = the point of a track that is being dragged, it must not catch on itself
  point(e, snap, line, i) {
    const b = planPoint(e.clientX, e.clientY);
    this.caught = null;
    if (snap) {
      const at = [b.x, b.y], q = this.drawing && this.drawing[this.drawing.length - 1];
      if (q && gapOf(q, at) < MEET) return [...q];
      // the switch where this piece of the track starts must not take its other end back
      const own = q ? this.p.switches.flatMap(v => v.symbols).map(m => [[m.x, m.y], ...legEnds(m)]).filter(m => m.some(l => gapOf(l, q) <= MEET)).flat() : [];
      // the nearest one counts; free legs of switches and their centers before ends of tracks
      const ends = [...freeLegs(this.p, line), ...this.p.switches.flatMap(v => v.symbols.map(z => [z.x, z.y])),
        ...this.p.sections.flatMap(u => u.lines).flatMap(c => [0, c.length - 1].filter(k => c !== line || k !== i).map(k => c[k]))]
        .filter(k => !q || ![q, ...own].some(o => gapOf(o, k) < .5));
      // on a small plan it catches from the same distance on the screen
      const reach = Math.min(24, Math.max(SNAP, 16 / canvas.getScreenCTM().a));
      const [k] = ends.map(k => [gapOf(k, at), k]).filter(k => k[0] < reach).sort((a, b) => a[0] - b[0]);
      const [corner] = q ? this.corners(q, at, reach).map(c => [gapOf(c, at), c]).sort((a, b) => a[0] - b[0]) : [];
      if (corner && (!k || corner[0] < k[0])) return corner[1];
      if (k) return [...this.caught = k[1]];
      // a branch has to start exactly on the track, which may lie off the grid
      const x = Math.round(b.x / GRID) * GRID, y = this.trackY([x, b.y], line);
      if (y !== b.y && Math.abs(y - b.y) < 8) {
        // a slanted piece ends in the direction that a leg of a switch has
        const slanted = q && q[0] + Math.sign(b.x - q[0]) * Math.abs(y - q[1]) / 2;
        return [q && y !== q[1] && Math.abs(slanted - b.x) <= 8 ? slanted : x, y];
      }
    }
    return [Math.round(b.x / GRID) * GRID, Math.round(b.y / GRID) * GRID];
  }

  /// Corners near `at` with which the track drawn from `q` goes exactly in the direction of a leg of a switch
  corners(q, at, reach) {
    const legs = this.p.switches.flatMap(v => v.symbols).flatMap(m => legEnds(m).map(l => ({l, center:[m.x, m.y], d:[l[0] - m.x, l[1] - m.y]})));
    const lines = this.p.sections.flatMap(u => u.lines), found = [];
    // before the leg where the track is going to end
    for (const {l, d} of legs) if (d[1] && (q[1] - l[1]) * d[1] > 0) {
      const c = [l[0] + (q[1] - l[1]) * d[0] / d[1], q[1]];
      if (gapOf(c, at) < reach && gapOf(c, q) > MEET) found.push(c);
    }
    // behind the leg where it starts, or on a track where a switch is going to be added
    const from = legs.find(({l}) => gapOf(l, q) <= MEET), branches = lines.some(c => c.slice(1).some((b, k) => b[1] === c[k][1] && gapOf(nearestOn(q, c[k], b), q) < .5));
    const base = from ? from.center[1] : q[1];
    // as high as another track there, or by the grid counted from the track with the switch
    const heights = lines.flatMap(c => c.slice(1).filter((b, k) => b[1] === c[k][1]).map(b => b[1])).filter(y => Math.abs(y - at[1]) <= GRID / 2);
    const y = heights.sort((a, b) => Math.abs(a - at[1]) - Math.abs(b - at[1]))[0] ?? base + Math.round((at[1] - base) / GRID) * GRID;
    for (const d of from ? [from.d] : branches ? [[10, 20], [-10, 20], [10, -20], [-10, -20]] : []) if ((y - q[1]) * d[1] > 0) {
      const beside = Math.abs((at[0] - q[0]) * d[1] - (at[1] - q[1]) * d[0]) / Math.hypot(...d);
      if (beside <= (from ? 8 : 5)) found.push([q[0] + (y - q[1]) * d[0] / d[1], y]);
    }
    return found;
  }

  /// A ring where the end of the track joins a switch or another track
  showCaught() {
    const [cx, cy] = this.caught || [0, 0];
    for (const [k, v] of Object.entries({cx, cy, display:this.caught ? "inline" : "none"})) this.mark.setAttribute(k, v);
  }

  // --- mouse and touch
  isSecond(e) { const last = this.pressed; return !!last && gapOf(last.at, [e.clientX, e.clientY]) < 6 && e.timeStamp - last.time < 600; }
  down(e) {
    if (e.button) return;
    // the last message must not cover the plan any longer; the second press of a double click belongs to the first
    if (!this.isSecond(e)) toastBox.hidden = true;
    // what is written in the form counts, although the form is about to disappear
    this.takeField();
    if (this.picking) {
      const g = e.target.closest("[data-list=switches],[data-list=sections]");
      if (g && this.picking.take) { if (g.dataset.list === "sections") this.picking.take(this.p.sections[+g.dataset.i]); } else if (g) pickCondition(g.dataset.list, +g.dataset.i);
      return;
    }
    if (this.tool === "area" || this.tool === "select" && e.shiftKey) return this.downInGroup(e);
    const b = this.point(e, this.tool === "track" && !e.altKey);
    if (this.tool === "track") {
      // the second press of a double click is not another point
      const at = [e.clientX, e.clientY];
      if (this.drawing && this.isSecond(e)) return;
      if (!this.drawing && this.sel) { this.sel = null; this.render(); }
      this.drawing = this.drawing || [];
      const p = this.drawing[this.drawing.length - 1], wrong = this.drawnOver(b);
      this.pressed = {at, time:e.timeStamp, wrong};
      if (wrong) return toast(wrong);
      if (!p || p[0] !== b[0] || p[1] !== b[1]) this.drawing = this.extended(b);
      this.preview.setAttribute("d", linesPath([this.drawing]));
      this.showCaught();
    } else if (this.tool === "switch") {
      if (this.addTo !== null) {
        const i = this.addTo;
        const symbol = this.newSymbol(b);
        if (this.placeSwitch(p => p.switches[i].symbols.push(symbol), symbol)) this.select("switches", i, this.p.switches[i].symbols.length - 1);
        return;
      }
      this.addSwitch(this.newSymbol(b));
    } else if (this.tool === "signal") {
      const [x, y] = e.altKey ? b : this.onTrack(b, 20);
      if (this.place(p => p.signals.push({name:say(`Signal ${p.signals.length + 1}`, `Návěstidlo ${p.signals.length + 1}`, `Signal ${p.signals.length + 1}`), x, y, left:false, shunting:false, stop:null, proceed:{}, distant:false}))) {
        this.select("signals", this.p.signals.length - 1);
      }
    } else if (this.tool === "distant") {
      const [x, y] = e.altKey ? b : this.onTrack(b, 20);
      if (this.place(p => (p.distant_signals ||= []).push({x, y, left:false, commands:{}}))) this.select("distant_signals", this.p.distant_signals.length - 1);
    } else if (this.tool === "turntable") {
      this.change(p => {
        const names = new Set((p.turntables ||= []).map(t => t.name)), base = say("Turntable", "Točna", "Drehscheibe");
        let name = base;
        for (let i = 2; names.has(name); i++) name = `${base} ${i}`;
        p.turntables.push({name, x:b[0], y:b[1], radius:60, time:20, tracks:[]});
        fitTracks(p, p.turntables[p.turntables.length - 1]);
      });
      this.select("turntables", this.p.turntables.length - 1);
    } else if (this.tool === "structure") {
      this.change(p => (p.structures ||= []).push({lines:[[[b[0] - 80, b[1]], [b[0] + 80, b[1]]]]}));
      this.select("structures", this.p.structures.length - 1);
    } else if (this.tool === "arrow") {
      const [x, y] = this.onTrack(b, 20);
      if (!lineAt(this.p, [x, y])) return toast(say("Click a track.", "Klikněte na kolej.", "Klicken Sie auf ein Gleis."));
      this.change(p => (p.arrows ||= []).push({x, y}));
      this.select("arrows", this.p.arrows.length - 1);
    } else if (this.tool === "crossing") {
      const [x, y] = e.altKey ? b : this.onTrack(b, 20);
      // across the nearest track, so along a vertical one the road is horizontal
      const [, along] = this.p.sections.flatMap(u => u.lines).flatMap(c => c.slice(1).map((o, k) => [gapOf(nearestOn([x, y], c[k], o), [x, y]), Math.abs(o[1] - c[k][1]) > Math.abs(o[0] - c[k][0])]))
        .sort((o, k) => o[0] - k[0])[0] || [];
      const [dx, dy] = along ? [40, 0] : [0, 40];
      this.change(p => (p.structures ||= []).push({lines:[[[x - dx, y - dy], [x + dx, y + dy]]], road:true}));
      this.select("structures", this.p.structures.length - 1);
    } else if (this.tool === "label") {
      this.change(p => p.labels.push({x:b[0], y:b[1], text:say("Label", "Text", "Beschriftung"), kind:"station"}));
      this.select("labels", this.p.labels.length - 1);
    } else {
      const u = e.target.closest(".handle"), g = e.target.closest("[data-list]");
      if (u) this.drag = {from:b, original:JSON.stringify(this.p), c:+u.dataset.c, b:+u.dataset.b};
      else if (g && this.group && keysOf(this.p, g.dataset).some(k => this.group.has(k))) this.drag = {from:b, original:JSON.stringify(this.p), group:this.group, hit:{list:g.dataset.list, i:+g.dataset.i, z:+g.dataset.z || 0}};
      else if (g) {
        this.group = null;
        this.sel = {list:g.dataset.list, i:+g.dataset.i, z:+g.dataset.z || 0}; this.at = null;
        this.drag = {from:b, original:JSON.stringify(this.p), z:+g.dataset.z};
        this.render();
      } else { this.sel = this.at = this.group = null; this.render(); return; }
      // capture on the canvas, which survives redrawing only until the next move
      canvas.setPointerCapture(e.pointerId); this.pointer = e.pointerId;
    }
  }
  /// Shift adds the clicked thing to the group or takes it out, on an empty place it draws a rectangle
  downInGroup(e) {
    const g = this.tool === "select" && e.target.closest("[data-list]"), old = this.group || new Set(this.sel ? keysOf(this.p, this.sel) : []);
    if (g) {
      const keys = keysOf(this.p, g.dataset), all = keys.every(k => old.has(k)), group = new Set(old);
      for (const k of keys) if (all) group.delete(k); else group.add(k);
      this.sel = this.at = null; this.group = group;
      return this.render();
    }
    const {x, y} = planPoint(e.clientX, e.clientY);
    this.drag = {corner:[x, y], to:[x, y], old:e.shiftKey ? old : new Set()};
    this.drag.frame = svg("path", {class:"frame"}, canvas);
    canvas.setPointerCapture(e.pointerId); this.pointer = e.pointerId;
  }
  moveGroup(e) {
    const t = this.drag;
    if (t.corner) {
      const {x, y} = planPoint(e.clientX, e.clientY), [ax, ay] = t.corner;
      t.to = [x, y];
      return t.frame.setAttribute("d", `M${ax} ${ay}H${x}V${y}H${ax}Z`);
    }
    const b = this.point(e), dx = b[0] - t.from[0], dy = b[1] - t.from[1];
    if (t.by && t.by[0] === dx && t.by[1] === dy || !t.by && !dx && !dy) return;
    t.by = [dx, dy];
    const before = JSON.parse(t.original), after = dx || dy ? moveGroup(before, t.group, dx, dy) : {p:before, group:t.group};
    this.p = after.p; this.group = after.group; t.moved = !!(dx || dy);
    this.drawCanvas(); canvas.setPointerCapture(this.pointer);
    t.before ||= collisions(before);
    t.wrong = after.wrong || newCollision(t.before, this.p);
    canvas.classList.toggle("wrong", !!t.wrong);
    refresh();
  }
  upGroup(t) {
    if (t.corner) {
      this.tool = "select"; this.sel = this.at = null;
      this.group = new Set([...t.old, ...groupIn(this.p, t.corner, t.to)]);
    } else if (!t.moved) { this.group = null; this.sel = t.hit; }         // only a click: this one alone
    else if (t.wrong) { this.p = JSON.parse(t.original); this.group = t.group; toast(t.wrong); }
    else {
      for (const [i, k] of (this.p.turntables || []).entries()) if (t.group.has(`turntables.${i}`)) fitTracks(this.p, k);
      fitSensors(JSON.parse(t.original), this.p);
      this.undoStack.push(t.original); this.redoStack = [];
    }
    this.render();
  }
  move(e) {
    if (this.drag && (this.drag.group || this.drag.corner)) return this.moveGroup(e);
    if (this.tool === "track") {
      const b = this.point(e, !e.altKey);
      if (this.drawing) this.preview.setAttribute("d", linesPath([this.extended(b)]));
      canvas.classList.toggle("wrong", !!this.drawnOver(b));
      return this.showCaught();
    }
    if (!this.drag) return;
    const t = this.drag, v = this.selected, b = t.c === undefined ? this.point(e) : this.point(e, !e.altKey && this.sel.list === "sections", v.lines[t.c], t.b);
    const o = JSON.parse(t.original)[this.sel.list][this.sel.i];
    const dx = b[0] - t.from[0], dy = b[1] - t.from[1];
    if (t.c !== undefined) {
      const line = this.bent(o.lines[t.c], t.b, b, v.lines[t.c]);
      // a platform must not shrink to a point that nobody can click
      if (this.sel.list === "sections" || gapOf(line[0], line[line.length - 1]) >= 2 * GRID) v.lines[t.c] = line;
    }
    else if (o.lines) v.lines = o.lines.map(c => c.map(p => [p[0] + dx, p[1] + dy]));
    else {
      // a click without a move changes nothing
      const from = this.sel.list === "switches" ? o.symbols[t.z] : o, q = [from.x + dx, from.y + dy], stays = !dx && !dy || e.altKey;
      const [x, y] = stays ? q : this.sel.list === "switches" ? this.onBranch(q) : ["signals", "distant_signals", "arrows"].includes(this.sel.list) ? this.onTrack(q, SNAP) : q;
      Object.assign(this.sel.list === "switches" ? v.symbols[t.z] : v, {x, y});
    }
    t.moved = JSON.stringify(this.p) !== t.original;
    this.drawCanvas(); this.showCaught(); canvas.setPointerCapture(this.pointer);
    t.before ||= collisions(JSON.parse(t.original));
    t.wrong = newCollision(t.before, this.p);
    canvas.classList.toggle("wrong", !!t.wrong);
    refresh();
  }
  up() {
    const t = this.drag;
    this.drag = null;
    if (t && (t.group || t.corner)) return this.upGroup(t);
    if (t && t.moved && t.wrong) {
      // it goes back to where it was
      this.p = JSON.parse(t.original);
      this.render();
      return toast(t.wrong);
    }
    if (t && t.moved) delete this.sel.middle;
    if (t && t.moved && this.sel.list === "turntables") fitTracks(this.p, this.selected);
    if (t && t.moved) fitSensors(JSON.parse(t.original), this.p);
    if (t && t.moved) { this.undoStack.push(t.original); this.redoStack = []; this.render(); }
    if (t && t.moved && t.c !== undefined && this.sel.list === "sections") { const b = this.selected.lines[t.c][t.b]; this.addSwitches(at => gapOf(at, b) <= MEET); }
  }
  /// The promise ends when the switches of the finished track are there
  finish() {
    const c = this.drawing;
    this.drawing = null;
    if (!c) return;
    if (c.length < 2) return this.drawCanvas();
    const i = this.addTo, onTrack = at => c.slice(1).some((b, k) => gapOf(nearestOn(at, c[k], b), at) <= MEET);
    if (i !== null && i !== undefined) {
      this.change(p => p.sections[i].lines.push(c));
      this.select("sections", i);
      return this.addSwitches(onTrack);
    }
    this.change(p => p.sections.push({sensor:null, name:"", lines:[c], dead_end:false, slow:false, length:null}));
    // the tool stays for the next track, and the form shows this one
    this.sel = {list:"sections", i:this.p.sections.length - 1, z:0};
    this.render();
    return this.addSwitches(onTrack);
  }
  stopPicking() { this.picking = false; if (this.table) renderRouteTable(); else this.showProperties(); }
  select(list, i, z = 0) { this.tool = "select"; this.picking = false; this.addTo = this.at = null; this.sel = {list, i, z}; this.render(); }
  /// Two switches of the plan never have the same address. Those that move together, as in a crossover,
  /// are one switch with more symbols, so it asks whether to make that out of them. True = set at once.
  setAddress(v, address) {
    const other = this.p.switches.find(o => o !== v && o.address === address);
    if (!other) { this.change(() => v.address = address); return true; }
    const o = $("#dialog"), name = other.name || say("Another switch", "Jiná výhybka", "Eine andere Weiche");
    const join = () => {
      const z = other.symbols.length + (this.sel.z || 0);
      this.change(p => {
        other.symbols.push(...v.symbols);
        other.sensors = [...new Set([...other.sensors, ...v.sensors])];
        p.switches.splice(p.switches.indexOf(v), 1);
        this.sel = {list:"switches", i:p.switches.indexOf(other), z};
      });
      o.close();
    };
    o.replaceChildren(html("form", {onsubmit:e => { e.preventDefault(); join(); }}, html("h3", {textContent:say(`Address ${address} belongs to: ${name}`, `Adresu ${address} už má: ${name}`, `Adresse ${address} gehört zu: ${name}`)}),
      html("p", {textContent:say("Do both switches always move together, as in a crossover? Hradlo then makes one switch with more symbols out of them. The name and settings of the first one stay.", "Přestavují se obě výhybky vždy najednou, jako v kolejové spojce? Hradlo z nich pak udělá jednu výhybku s více značkami. Zůstane jméno a nastavení té první.", "Stellen sich beide Weichen immer zusammen, wie in einer Gleisverbindung? Hradlo macht dann daraus eine Weiche mit mehreren Symbolen. Name und Einstellungen der ersten bleiben.")}),
      html("div", {className:"actions"},
        html("button", {type:"button", textContent:say("Cancel", "Zrušit", "Abbrechen"), onclick:() => o.close()}),
        html("button", {className:"primary", textContent:say("Join them", "Spojit je", "Verbinden")}))));
    // also after the key Esc the field shows the address that the switch really has
    o.addEventListener("close", () => this.showProperties(), {once:true});
    o.showModal();
    return false;
  }
  /// Height of the nearest horizontal track, so that a symbol sits exactly on it
  trackY([x, y], except) {
    let n = [20, y];
    for (const c of this.p.sections.flatMap(u => u.lines).filter(c => c !== except)) c.slice(1).forEach((b, i) => {
      const a = c[i], d = Math.abs(a[1] - y);
      if (a[1] === b[1] && x >= Math.min(a[0], b[0]) - 20 && x <= Math.max(a[0], b[0]) + 20 && d < n[0]) n = [d, a[1]];
    });
    return n[1];
  }
  /// The place on the nearest track, whatever its direction, or the point itself when no track is within
  /// `reach`. Tracks may lie off the grid, so a signal or a switch moved only by the grid would miss them.
  onTrack(q, reach) {
    let best = null, near = reach;
    for (const c of this.p.sections.flatMap(u => u.lines)) c.slice(1).forEach((b, i) => {
      const a = c[i], gap = gapOf(nearestOn(q, a, b), q);
      if (gap < near && gapOf(a, b)) { near = gap; best = [a, b]; }
    });
    if (!best) return q;
    // along the track it keeps its place in the grid
    const [a, b] = best, k = Math.abs(b[0] - a[0]) >= Math.abs(b[1] - a[1]) ? 0 : 1, t = Math.max(0, Math.min(1, (q[k] - a[k]) / (b[k] - a[k])));
    return [a[0] + t * (b[0] - a[0]), a[1] + t * (b[1] - a[1])];
  }
  /// The same for a switch: it belongs first of all to the place where tracks meet
  onBranch(q) {
    const ends = this.p.sections.flatMap(u => u.lines).flatMap(c => [c[0], c[c.length - 1]]);
    const [end] = ends.map(e => [gapOf(e, q), e]).filter(e => e[0] < GRID).sort((a, b) => a[0] - b[0]);
    return end ? end[1] : this.onTrack(q, SNAP);
  }
  /// New switch symbol; guesses the branch direction from a slanted track nearby. If it fits the
  /// track there in no direction, the track is a slanted one.
  newSymbol([x, y0]) {
    const y = this.trackY([x, y0]), t = [], before = collisions(this.p);
    const fits = m => !newCollision(before, {...this.p, switches:[...this.p.switches, {name:"", symbols:[m]}]});
    for (const right of [true, false]) for (const down of [true, false]) {
      const k = [x + (right ? 10 : -10), y + (down ? 20 : -20)];
      t.push([Math.min(1e9, ...this.p.sections.map(u => distance(k, u))), {x, y, right, down}]);
    }
    const all = t.sort((a, b) => a[0] - b[0]).map(k => k[1]);
    return all.find(fits) || all.map(m => ({...m, slanted:true})).find(fits) || all[0];
  }
  /// Turns the selected switch, signal, track or platform; labels and turntables have no direction
  turn() {
    const v = !this.drag && this.selected, {list} = this.sel || {};
    if (v && list === "switches") this.change(() => {
      const m = v.symbols[this.sel.z || 0] || v.symbols[0];   // right down, left down, left up, right up
      [m.right, m.down] = m.down ? m.right ? [false, true] : [false, false] : m.right ? [true, true] : [true, false];
    });
    else if (v && ["signals", "distant_signals"].includes(list)) this.change(() => v.left = !v.left);
    else if (v && list === "arrows") this.change(() => v.other_side = !v.other_side);
    else if (v && v.lines) {
      // around one place of the grid, so that the fourth turn brings the track back
      const middle = i => { const k = v.lines.flat().map(b => b[i]); return Math.round((Math.min(...k) + Math.max(...k)) / 2 / GRID) * GRID; };
      const [cx, cy] = this.sel.middle ||= [middle(0), middle(1)];
      this.change(() => v.lines = v.lines.map(c => c.map(([x, y]) => [cx + cy - y, cy - cx + x])));
    }
  }
  deleteSelected() {
    const group = this.group;
    if (group && !this.drag) { this.group = null; return this.change(p => deleteGroup(p, group)); }
    if (!this.sel) return;
    const {list, i} = this.sel;
    this.sel = null;
    this.change(p => p[list].splice(i, 1));
  }

  // --- finding an address: waits for the first change the program hears
  learn(what, done) {
    this.learning = {what, before:JSON.stringify(state[what]), done};
    this.showProperties();
    refresh();
  }
  get findsSensor() { return !!this.learning && this.learning.what === "sensors"; }
  /// How fast automatic trains go through the section: one choice instead of a limit beside a mark of a slow section
  speedFields(v, d, input, toNumber, reject) {
    const kind = v.slow ? 2 : v.max_kmh ? 1 : 0;
    const choice = html("select", {id:"sectionSpeed", onchange:() => this.change(() => {
      v.slow = choice.selectedIndex === 2;
      if (choice.selectedIndex === 1) v.max_kmh = 50; else delete v.max_kmh;
    })}, ...[say("Line speed of the train", "Traťová rychlost vlaku", "Streckengeschwindigkeit des Zuges"), say("Line speed with a limit", "Traťová s omezením", "Streckengeschwindigkeit mit Begrenzung"), say("Station speed of the train", "Staniční rychlost vlaku", "Bahnhofsgeschwindigkeit des Zuges")].map(textContent => html("option", {textContent})));
    choice.selectedIndex = kind;
    d.push(html("label", {}, say("Speed of automatic trains", "Rychlost automatických vlaků", "Geschwindigkeit automatischer Züge"), choice));
    if (kind === 1) {
      input(say("At most (km/h)", "Nejvýše (km/h)", "Höchstens (km/h)"), v.max_kmh, t => {
        const n = toNumber(t, 500);
        if (n === null) return reject(say("The highest speed is 1 to 500 km/h.", "Nejvyšší rychlost je 1 až 500 km/h.", "Die Höchstgeschwindigkeit ist 1 bis 500 km/h."));
        this.change(() => v.max_kmh = n);
      }, {inputMode:"numeric", id:"maxSpeed"});
      if (!scaleNow()) d.push(html("label", {}, say("Scale of the layout", "Měřítko kolejiště", "Maßstab der Anlage"), scaleChoice()));
      const note = this.limitNote();
      if (note) d.push(html("p", {id:"limitNote", textContent:note}));
    }
    if (kind < 2 && v.sensor && this.p.switches.some(s => s.sensors.includes(v.sensor))) d.push(html("p", {textContent:say("Over switches trains always keep their station speed.", "Přes výhybky jedou vlaky vždy staniční rychlostí.", "Über Weichen fahren Züge immer mit Bahnhofsgeschwindigkeit.")}));
  }
  /// Which locomotives can not go by a limit in km/h
  limitNote() {
    if (!scaleNow()) return say("Without a scale, trains keep their station speed here.", "Bez měřítka tu vlaky jedou staniční rychlostí.", "Ohne Maßstab fahren Züge hier mit Bahnhofsgeschwindigkeit.");
    const coupled = new Set(this.p.locomotives.flatMap(l => (l.helpers || []).map(h => h.address))), all = this.p.locomotives.filter(l => !coupled.has(l.address) && !knowsSpeed(l.address));
    if (!all.length) return "";
    const names = all.slice(0, 5).map(l => l.name || l.address).join(", ") + (all.length > 5 ? say(` and ${all.length - 5} more`, ` a další (${all.length - 5})`, ` und ${all.length - 5} weitere`) : "");
    return say(`Without a measured speed, at station speed here: ${names}.`, `Bez změřené rychlosti, pojedou tu staniční: ${names}.`, `Ohne gemessene Geschwindigkeit, hier mit Bahnhofsgeschwindigkeit: ${names}.`);
  }
  /// What the sensor of the selected track says now; on the plan a selected track has another color
  sensorState() {
    const [o, flickers] = state.sensors[this.selected.sensor] || [null];
    return o === null ? say("The sensor has not reported yet.", "Snímač se ještě neohlásil.", "Der Melder hat sich noch nicht gemeldet.")
      : flickers ? say("The sensor loses contact.", "Snímač ztrácí kontakt.", "Der Melder verliert den Kontakt.")
      : o ? say("The track is occupied now.", "Kolej je teď obsazená.", "Das Gleis ist jetzt besetzt.") : say("The track is free now.", "Kolej je teď volná.", "Das Gleis ist jetzt frei.");
  }
  onState() {
    const shown = $("#sensorState");
    if (shown && this.sel && this.sel.list === "sections" && this.selected.sensor) text(shown, this.sensorState());
    if (!this.learning) return;
    const before = JSON.parse(this.learning.before), now = state[this.learning.what];
    const h = v => Array.isArray(v) ? v[0] : v;
    // otherwise a flickering sensor would be reported instead of the right one
    const a = Object.keys(now).find(a => !(Array.isArray(now[a]) && now[a][1]) && before[a] !== undefined
      ? h(now[a]) !== h(before[a]) && (this.learning.what === "switches" || h(now[a]) === true)
      : before[a] === undefined && h(now[a]) !== null && h(now[a]) !== undefined);
    if (this.learning.what === "sensors") for (const b in now) if (before[b] && now[b][0] === false) before[b][0] = false;
    this.learning.before = JSON.stringify(before);
    if (a === undefined) return;
    const f = this.learning.done;
    this.learning = null;
    f(+a);
  }
  learnButton(label, hint, what, f) {
    if (this.learning) return html("div", {}, html("p", {textContent:hint}),
      html("button", {type:"button", textContent:say("Stop waiting", "Přestat čekat", "Nicht mehr warten"), onclick:() => { this.learning = null; this.showProperties(); refresh(); }}));
    return html("button", {type:"button", textContent:label, onclick:() => this.learn(what, f)});
  }

  // --- right panel
  /// Names of stations on the plan
  stations() { return [...new Set(this.p.sections.map(u => u.station).filter(Boolean))].sort((a, b) => a.localeCompare(b, LOCALE)); }
  stationField(input, value, act) {
    const e = input(say("Station", "Stanice", "Bahnhof"), value, act, {id:"station", maxLength:60, title:say("Empty for tracks on the line", "Koleje na trati ji nemají", "Leer bei Gleisen auf der Strecke")});
    e.setAttribute("list", "stationNames");
    e.after(html("datalist", {id:"stationNames"}, ...this.stations().map(value => html("option", {value}))));
  }
  showProperties() {
    const f = $("#properties"), v = this.selected, d = [];
    if (this.picking.take && (!v || this.sel.list !== "switches")) this.picking = false;
    f.hidden = this.table; $("#plan").classList.toggle("picking", !!this.picking); setPressed(this.buttons.routes, this.table);
    f.onsubmit = e => e.preventDefault();
    const heading = t => d.push(html("h3", {textContent:t}));
    const input = (...a) => { const [l, e] = field(...a); d.push(l); return e; };
    const toNumber = (t, max) => /^\d+$/.test(t) && +t >= 1 && +t <= max ? +t : null;
    const reject = t => { toast(t); this.showProperties(); };
    const checkbox = (label, on, f) => d.push(html("label", {className:"inline"},
      html("input", {type:"checkbox", checked:on, onchange:e => this.change(() => f(e.target.checked))}), label));
    const deleteButton = () => d.push(html("button", {type:"button", className:"danger", textContent:say("Delete", "Smazat", "Löschen"), onclick:() => this.deleteSelected()}));
    const freeSignal = () => freeAddress(this.p, [...this.p.signals, ...(this.p.distant_signals || [])].flatMap(commandsOf).flatMap(outputsOf).map(o => ({address:o[0]})));
    this.mistakeList = html("div", {className:"mistakes"});
    if (this.group) {
      const count = new Set([...this.group].map(k => k.split(".").slice(0, 2).join("."))).size;
      heading(say(`Selected things: ${count}`, `Vybráno položek: ${count}`, `Ausgewählt: ${count}`));
      d.push(html("p", {textContent:say("Drag any of them, all of them move together. Tracks that lead out stretch and bend.", "Přetáhněte kteroukoli z nich a přesunou se všechny. Koleje, které vedou ven, se natáhnou a ohnou.", "Ziehen Sie an einem davon, dann bewegen sich alle zusammen. Hinausführende Gleise werden gedehnt und gebogen.")}),
        html("p", {textContent:say("A click with the key Shift adds a thing or takes it out.", "Kliknutí s klávesou Shift položku přidá nebo odebere.", "Ein Klick mit der Umschalttaste fügt etwas hinzu oder nimmt es weg.")}));
      const tracks = [...new Set([...this.group].filter(k => k.startsWith("sections.")).map(k => this.p.sections[k.split(".")[1]]))];
      if (tracks.length) {
        const same = new Set(tracks.map(u => u.station || "")).size === 1;
        this.stationField(input, same ? tracks[0].station || "" : "", t => this.change(() => tracks.forEach(u => { if (t) u.station = t; else delete u.station; })));
      }
      deleteButton();
    } else if (!v) {
      heading(say("Layout plan", "Plán kolejiště", "Gleisplan"));
      d.push(html("p", {textContent:HINTS[this.tool]}));
      if (this.tool === "select") {
        d.push(this.mistakeList);
        if (this.p.signals.length) checkbox(say("Trains may also stop on a track without a signal", "Vlaky smí zastavit i na koleji bez návěstidla", "Züge dürfen auch auf einem Gleis ohne Signal halten"), !!this.p.by_sections, x => this.p.by_sections = x);
        if (this.p.signals.length || (this.p.distant_signals || []).length) {
          const system = html("select", {id:"signalling", onchange:() => this.change(() => { if (system.value === "czech") delete this.p.signal_system; else this.p.signal_system = system.value; })},
            ...Object.entries(SIGNALLING).map(([value, {name}]) => html("option", {value, textContent:name})));
          system.value = this.p.signal_system || "czech";
          d.push(html("label", {}, say("Signalling system", "Návěstní soustava", "Signalsystem"), system));
        }
        d.push(html("label", {title:say("For speeds in km/h and real lengths", "Pro rychlosti v km/h a skutečné délky", "Für Geschwindigkeiten in km/h und wirkliche Längen")}, say("Scale of the layout", "Měřítko kolejiště", "Maßstab der Anlage"), scaleChoice()));
        if (state.bridged) checkbox(say("Swap straight and diverging for all switches and signals", "Prohodit přímo a odbočku u všech výhybek a návěstidel", "Gerade und abzweigend für alle Weichen und Signale vertauschen"), this.p.swapped_outputs, x => this.p.swapped_outputs = x);
        if (state.protocols || this.p.motorola_accessories) checkbox(say("Switches and signals have Motorola decoders", "Výhybky a návěstidla mají dekodéry Motorola", "Weichen und Signale haben Motorola-Decoder"), !!this.p.motorola_accessories, x => { if (x) this.p.motorola_accessories = true; else delete this.p.motorola_accessories; });
        d.push(html("button", {type:"button", className:"danger", textContent:say("Start with an empty plan", "Začít s prázdným plánem", "Mit leerem Gleisplan beginnen"),
          onclick:() => { this.change(p => { p.sections = []; p.switches = []; p.labels = []; p.signals = []; p.trains = []; for (const l of p.locomotives) if (l.drive) delete l.drive.stops; delete p.turntables; delete p.structures; delete p.arrows; delete p.distant_signals; delete p.rules; }); toast(say("The plan is empty. Get it back by the arrow Undo.", "Plán je prázdný. Vrátíte ho šipkou Zpět.", "Der Gleisplan ist leer. Zurück holen Sie ihn mit dem Pfeil Rückgängig.")); }}));
      }
    } else if (this.sel.list === "arrows") {
      heading(say("Direction of the ride", "Směr jízdy na trati", "Fahrtrichtung"));
      d.push(html("p", {textContent:say("Shows the direction of the train route that is set over the line, between the nearest switches. The look of a relay desk shows it only here.", "Ukazuje směr jízdní cesty postavené na trati mezi nejbližšími výhybkami. Vzhled reléového pultu ji ukazuje jen tady.", "Zeigt die Richtung der Fahrstraße, die auf der Strecke zwischen den nächsten Weichen eingestellt ist. Das Aussehen Relaisstellpult zeigt ihn nur hier.")}));
      checkbox(say("On the other side of the track", "Na druhé straně koleje", "Auf der anderen Seite des Gleises"), !!v.other_side, x => v.other_side = x);
      checkbox(say("The line has a consent", "Trať má traťový souhlas", "Die Strecke hat eine Erlaubnis"), !!v.consent, x => v.consent = x);
      if (v.consent) d.push(html("p", {textContent:say("The line is open only for one direction. It turns by itself with a route when all of it is free, or by a click on the arrow.", "Trať je otevřená jen pro jeden směr. Otočí se sama s jízdní cestou, když je celá volná, nebo kliknutím na šipku.", "Die Strecke ist nur für eine Richtung offen. Sie wechselt von selbst mit einer Fahrstraße, wenn sie ganz frei ist, oder mit einem Klick auf den Pfeil.")}));
      deleteButton();
    } else if (this.sel.list === "structures") {
      heading(v.road ? say("Level crossing", "Přejezd", "Bahnübergang") : say("Platform or bridge", "Nástupiště nebo most", "Bahnsteig oder Brücke"));
      d.push(html("p", {textContent:say("Only a drawing, trains do not know about it. Drag its ends, the key R turns it.", "Jen kresba, vlaky o ní nevědí. Přetáhněte její konce, klávesa R ji otočí.", "Nur eine Zeichnung, Züge wissen nichts davon. Ziehen Sie die Enden, die Taste R dreht sie.")}));
      deleteButton();
    } else if (this.sel.list === "turntables") {
      tableProperties(this, v, {heading, input, checkbox, reject, toNumber, add:(...e) => d.push(...e), deleteButton});
    } else if (this.sel.list === "sections") {
      heading(say("Track", "Kolej", "Gleis"));
      input(say("Name", "Název", "Name"), v.name, t => this.change(() => v.name = t), {maxLength:60});
      this.stationField(input, v.station || "", t => this.change(() => { if (t) v.station = t; else delete v.station; }));
      input(say("Number of the occupancy sensor", "Číslo snímače obsazení", "Nummer des Belegtmelders"), v.sensor, t => {
        const n = toNumber(t, 4096);
        if (t && n === null) return reject(say("A sensor number is 1 to 4096.", "Číslo snímače je 1 až 4096.", "Eine Meldernummer ist 1 bis 4096."));
        this.change(() => v.sensor = n);
      }, {inputMode:"numeric", id:"sensorNumber", onkeydown:e => {
        // one number after another when they are filled in from the list of mistakes
        if (e.key !== "Enter" || !this.at || !e.target.value.trim()) return;
        e.preventDefault(); this.takeField();
        if (this.selected && this.selected.sensor !== null) this.nextMistake();
      }});
      if (v.sensor) d.push(html("p", {id:"sensorState", textContent:this.sensorState()}));
      if (state.bridged) d.push(html("p", {textContent:say(`For this command station it is: ${state.sensorNumbers}.`, `U této centrály je to ${state.sensorNumbers}.`, `Bei dieser Zentrale ist das: ${state.sensorNumbers}.`)}));
      d.push(this.learnButton(say("Find the sensor by a train", "Zjistit snímač vlakem", "Melder mit einem Zug finden"), say("Drive a train into this section, the number is then filled in…", "Vjeďte vlakem do tohoto úseku, číslo se potom doplní…", "Fahren Sie mit einem Zug in diesen Abschnitt, die Nummer wird dann eingetragen…"), "sensors",
        a => { this.change(() => v.sensor = a); toast(say(`Sensor ${a} set.`, `Snímač ${a} nastaven.`, `Melder ${a} eingetragen.`)); }));
      d.push(html("button", {type:"button", textContent:say("Draw another part", "Přikreslit další část", "Weiteren Teil zeichnen"), onclick:() => {
        const i = this.sel.i; this.setTool("track"); this.addTo = i; }}));
      input(say("Length in cm", "Délka v cm", "Länge in cm"), v.length, t => {
        const n = toNumber(t, 100000);
        if (t && n === null) return reject(say("A length is 1 to 100000 cm.", "Délka je 1 až 100000 cm.", "Eine Länge ist 1 bis 100000 cm."));
        this.change(() => v.length = n);
      }, {inputMode:"numeric"});
      this.speedFields(v, d, input, toNumber, reject);
      if (v.sensor) input(say("Believe free after (s)", "Uvolnění brát po (s)", "Freimeldung verzögern um (s)"), v.free_delay ? v.free_delay.toLocaleString(LOCALE) : "", t => {
        const n = +t.trim().replace(",", ".");
        if (!(n >= 0 && n <= 60)) return reject(say("A delay is 0 to 60 s.", "Zpoždění je 0 až 60 s.", "Eine Verzögerung ist 0 bis 60 s."));
        this.change(() => v.free_delay = Math.round(n * 10) / 10);
      }, {inputMode:"decimal", title:say("Hides short losses of contact", "Skryje krátké výpadky kontaktu", "Überbrückt kurze Kontaktverluste")});
      checkbox(say("Dead end (a buffer stop at its end)", "Kusá kolej (na konci zarážedlo)", "Stumpfgleis (am Ende ein Prellbock)"), v.dead_end, x => v.dead_end = x);
      deleteButton();
    } else if (this.sel.list === "signals") {
      heading(say("Signal", "Návěstidlo", "Signal"));
      input(say("Name", "Název", "Name"), v.name, t => this.change(() => v.name = t), {maxLength:60});
      checkbox(say("For trains going left", "Platí pro jízdu doleva", "Für Züge nach links"), v.left, x => v.left = x);
      // one of them, so it is one choice
      const kind = html("select", {id:"signalKind", onchange:() => this.change(() => {
        const shunting = kind.selectedIndex === 2;
        if (kind.selectedIndex === 1) v.automatic = true; else delete v.automatic;
        if (shunting === !!v.shunting) return;
        v.shunting = shunting;
        const c = v.proceed.shunting || v.proceed.clear || Object.values(v.proceed)[0];
        v.proceed = c ? {[shunting ? "shunting" : "clear"]:c} : {};
      })}, ...[say("Main signal", "Hlavní návěstidlo", "Hauptsignal"), say("Automatic block signal", "Oddílové návěstidlo autobloku", "Selbstblocksignal"), say("Shunting signal", "Seřaďovací návěstidlo", "Rangiersignal")].map(textContent => html("option", {textContent})));
      kind.selectedIndex = v.shunting ? 2 : v.automatic ? 1 : 0;
      d.push(html("label", {}, say("Kind", "Druh", "Art"), kind));
      if (v.automatic) d.push(html("p", {textContent:say("Clears by itself when the next section is free.", "Povolí jízdu samo, když je další úsek volný.", "Zeigt von selbst Fahrt, wenn der nächste Abschnitt frei ist.")}));
      const stations = this.stations();
      if (stations.length || v.station) {
        // without a choice it belongs to the tracks around it
        const choice = html("select", {id:"signalStation", onchange:() => this.change(() => { if (choice.selectedIndex) v.station = choice.value; else delete v.station; })},
          html("option", {textContent:say("by the tracks", "podle kolejí", "nach den Gleisen")}), html("option", {value:"", textContent:say("none, it stands on the line", "žádná, stojí na trati", "keiner, es steht auf der Strecke")}),
          ...[...new Set([...stations, ...(v.station ? [v.station] : [])])].map(value => html("option", {value, textContent:value})));
        choice.selectedIndex = v.station == null ? 0 : [...choice.options].findIndex((o, i) => i && o.value === v.station);
        d.push(html("label", {}, say("Station that sets routes from it", "Stanice, která od něj staví cesty", "Bahnhof, der von ihm Fahrstraßen einstellt"), choice));
      }
      if (!v.shunting) checkbox(say("Has a distant signal (entry from a long line)", "Má předvěst (vjezd z dlouhé trati)", "Hat ein Vorsignal (Einfahrt von einer langen Strecke)"), v.distant, x => v.distant = x);
      if (!v.shunting) input(say("At stop, trains halt after (s)", "Na Stůj zastavit po (s)", "Bei Halt anhalten nach (s)"), v.stops_after ? v.stops_after.toLocaleString(LOCALE) : "", t => {
        const n = +t.trim().replace(",", ".");
        if (!(n >= 0 && n <= 60)) return reject(say("The time is 0 to 60 s.", "Čas je 0 až 60 s.", "Die Zeit ist 0 bis 60 s."));
        this.change(() => v.stops_after = Math.round(n * 10) / 10);
      }, {inputMode:"decimal", title:say("Counted from entering the section in front of the signal, for automatic trains", "Počítá se od vjezdu do úseku před návěstidlem, pro automatické vlaky", "Gezählt ab der Einfahrt in den Abschnitt vor dem Signal, für automatische Züge")});
      if (!v.shunting && v.stops_after) d.push(html("p", {textContent:say("For locomotives that have no stopping time of their own for this track.", "Platí pro lokomotivy, které pro tuhle kolej nemají vlastní čas zastavení.", "Gilt für Loks, die für dieses Gleis keine eigene Anhaltezeit haben.")}));
      if (!v.shunting) checkbox(!signallingOf(this.p).repeats ? say("The next signal is nearer than the braking distance (the one before warns too)", "Další návěstidlo je blíž než na zábrzdnou vzdálenost (předvěstí ho i to předchozí)", "Das nächste Signal ist näher als der Bremsweg (auch das vorherige kündigt es an)")
        : say("The next signal is nearer than the braking distance (repeats the warning)", "Další návěstidlo je blíž než na zábrzdnou vzdálenost (opakuje předvěstění)", "Das nächste Signal ist näher als der Bremsweg (wiederholt die Vorankündigung)"), !!v.near, x => v.near = x);
      d.push(html("h4", {textContent:say("Commands for aspects", "Povely pro návěsti", "Befehle für Signalbegriffe")}), ...signalFields(this.p, v, freeSignal, f => this.change(f), reject),
        html("p", {textContent:v.shunting ? say("Without an address the signal changes only on the plan.", "Bez adresy se návěstidlo mění jen na plánku.", "Ohne Adresse ändert sich das Signal nur im Gleisplan.")
          : say("Fill in only the aspects the signal has. Instead of a missing one it shows a stricter one. Without addresses it changes only on the plan.", "Vyplňte jen návěsti, které návěstidlo umí. Místo chybějící ukáže přísnější. Bez adres se mění jen na plánku.", "Tragen Sie nur die Begriffe ein, die das Signal hat. Statt eines fehlenden zeigt es einen strengeren. Ohne Adressen ändert es sich nur im Gleisplan.")}));
      deleteButton();
    } else if (this.sel.list === "distant_signals") {
      heading(say("Distant signal", "Předvěst", "Vorsignal"));
      d.push(html("p", {textContent:say("Belongs to the next main signal on the track and says in advance what it shows. Trains do not stop at it.", "Patří k nejbližšímu hlavnímu návěstidlu na koleji a předem říká, co ukazuje. Vlaky u ní nezastavují.", "Gehört zum nächsten Hauptsignal auf dem Gleis und sagt im Voraus, was es zeigt. Züge halten dort nicht.")}));
      checkbox(say("For trains going left", "Platí pro jízdu doleva", "Für Züge nach links"), v.left, x => v.left = x);
      if (v.repeats || !["csd1954", "mechanical"].includes(this.p.signal_system)) checkbox(say("Repeats another distant signal, nearer than the braking distance", "Opakovací, blíž než na zábrzdnou vzdálenost", "Wiederholer, näher als der Bremsweg"), !!v.repeats, x => {
        v.repeats = x;
        v.commands = Object.fromEntries(Object.entries(v.commands).map(([id, c]) => [x ? `repeat_${id}` : id.replace("repeat_", ""), c]));
      });
      d.push(html("h4", {textContent:say("Commands for aspects", "Povely pro návěsti", "Befehle für Signalbegriffe")}), ...signalFields(this.p, v, freeSignal, f => this.change(f), reject),
        html("p", {textContent:say("Fill in only the aspects the signal has. Instead of a missing one it shows a stricter one. Without addresses it changes only on the plan.", "Vyplňte jen návěsti, které předvěst umí. Místo chybějící ukáže přísnější. Bez adres se mění jen na plánku.", "Tragen Sie nur die Begriffe ein, die das Signal hat. Statt eines fehlenden zeigt es einen strengeren. Ohne Adressen ändert es sich nur im Gleisplan.")}));
      deleteButton();
    } else if (this.sel.list === "switches") {
      heading(say("Switch", "Výhybka", "Weiche"));
      input(say("Name", "Název", "Name"), v.name, t => this.change(() => v.name = t), {maxLength:60});
      d.push(html("button", {type:"button", textContent:say("Turn the diverging leg", "Otočit odbočku", "Abzweigenden Strang drehen"), title:say("Key R", "Klávesa R", "Taste R"), onclick:() => this.turn()}));
      const symbol = v.symbols[this.sel.z || 0] || v.symbols[0];
      checkbox(say("Lies on a slanted track (the diverging leg is level)", "Leží na šikmé koleji (odbočka vodorovně)", "Liegt auf einem schrägen Gleis (der abzweigende Strang ist waagerecht)"), !!symbol.slanted, x => symbol.slanted = x);
      checkbox(say("Without a drive, a train coming from behind moves it", "Bez přestavníku, přehodí ji vlak jedoucí po hrotu", "Ohne Antrieb, ein Zug von hinten stellt sie um"), !!v.undriven, x => {
        v.address = x ? freeUndriven(this.p) : freeAddress(this.p, this.p.switches);
        if (x) { v.undriven = true; v.inverted = false; } else delete v.undriven;
      });
      if (v.undriven) d.push(html("p", {textContent:say("Hradlo sets no route over it against the blades, where the train would have to choose the leg.", "Proti hrotu, kde by vlak musel volit větev, přes ni Hradlo žádnou cestu nepostaví.", "Gegen die Spitze, wo der Zug den Strang wählen müsste, stellt Hradlo keine Fahrstraße über sie ein.")}));
      else input(say("Address", "Adresa", "Adresse"), v.address, t => {
        const n = toNumber(t, 2048);
        if (n === null) return reject(say("The address of a switch is 1 to 2048.", "Adresa výhybky je 1 až 2048.", "Die Adresse einer Weiche ist 1 bis 2048."));
        this.setAddress(v, n);
      }, {inputMode:"numeric"});
      if (!v.undriven) d.push(this.learnButton(say("Find the address by moving it", "Zjistit adresu přestavením", "Adresse durch Stellen finden"), say("Move the switch by another throttle, the address is filled in by itself…", "Přestavte výhybku jiným ovladačem, adresa se doplní sama…", "Stellen Sie die Weiche mit einem anderen Fahrregler, die Adresse wird von selbst eingetragen…"), "switches",
        a => { if (this.setAddress(v, a)) toast(say(`Address ${a} set.`, `Adresa ${a} nastavena.`, `Adresse ${a} eingetragen.`)); }));
      if (!v.undriven) checkbox(say("Wired the other way round (tick it when the switch moves opposite to the plan)", "Obráceně zapojená (zaškrtněte, když se přestavuje opačně než na plánku)", "Umgekehrt verdrahtet (anhaken, wenn die Weiche entgegengesetzt zum Gleisplan stellt)"), !!v.inverted, x => v.inverted = x);
      const speed = html("select", {onchange:() => this.change(() => { if (+speed.value === USUAL_SPEED) delete v.speed; else v.speed = +speed.value; })},
        ...[...SPEEDS].reverse().filter(x => { const {speeds} = signallingOf(this.p); return !speeds || speeds.includes(x) || x === v.speed; }).map(x => html("option", {value:x, textContent:`${x} km/h`})));
      speed.value = v.speed || USUAL_SPEED;
      d.push(html("label", {title:say("Only for the signals, trains do not go by it", "Jen pro návěstidla, vlaky se podle ní neřídí", "Nur für die Signale, Züge richten sich nicht danach")}, say("Speed over the diverging leg, for the signals", "Rychlost odbočkou, pro návěstidla", "Geschwindigkeit über den abzweigenden Strang, für die Signale"), speed));
      const f = v.feedback || {}, contacts = [f.straight, f.diverging].filter(Boolean).length;
      const choice = (label, options, chosen, act) => { const e = html("select", {onchange:() => this.change(() => act(e.selectedIndex))}, ...options.map(textContent => html("option", {textContent}))); e.selectedIndex = chosen; d.push(html("label", {}, label, e)); };
      const contact = (label, side) => input(label, f[side], t => {
        const n = toNumber(t, 4096);
        if (n === null) return reject(say("A sensor number is 1 to 4096.", "Číslo snímače je 1 až 4096.", "Eine Meldernummer ist 1 bis 4096."));
        this.change(() => f[side] = n);
      }, {inputMode:"numeric"});
      choice(say("Feedback", "Zpětná vazba", "Rückmeldung"),
        [say("None", "Žádná", "Keine"), say("One sensor", "Jeden snímač", "Ein Melder"), say("Two sensors", "Dva snímače", "Zwei Melder")], contacts, k => {
          if (!k) return delete v.feedback;
          v.feedback = k === 1 ? {diverging:f.diverging || freeSensor(this.p)} : {...f};
          if (k === 2) for (const side of ["straight", "diverging"]) v.feedback[side] ||= freeSensor(this.p);
        });
      if (contacts === 1) {
        const side = f.straight ? "straight" : "diverging";
        contact(say("Number of the sensor", "Číslo snímače", "Nummer des Melders"), side);
        choice(say("The contact is on when the switch is set", "Kontakt je sepnutý, když je výhybka", "Der Kontakt ist geschlossen, wenn die Weiche liegt"),
          [say("straight", "přímo", "gerade"), say("diverging", "odbočkou", "abzweigend")], +!f.straight, k => v.feedback = {[k ? "diverging" : "straight"]:f[side]});
        if (v.symbols.length > 1) d.push(html("p", {textContent:say("Two switches have this address. One sensor does not notice when only one of them moves.", "Tuhle adresu mají dvě výhybky. Jeden snímač nepozná, že se přestavila jen jedna z nich.", "Zwei Weichen haben diese Adresse. Ein Melder merkt nicht, wenn sich nur eine davon stellt.")}));
      } else if (contacts) {
        contact(say("Sensor of the straight position", "Snímač polohy přímo", "Melder der geraden Lage"), "straight");
        contact(say("Sensor of the diverging position", "Snímač polohy odbočkou", "Melder der abzweigenden Lage"), "diverging");
      }
      if (!v.undriven) {
        const add = s => this.change(() => { if (!v.sensors.includes(s)) v.sensors = [...v.sensors, s]; }), box = html("div", {className:"tracks"}, html("span", {textContent:say("Do not move it when these tracks are occupied", "Nepřestavovat, když jsou obsazené koleje", "Nicht stellen, wenn diese Gleise besetzt sind")}), ...trackRows(this.p, v.sensors, all => this.change(() => v.sensors = all)));
        box.append(this.picking ? html("div", {className:"picker"}, html("p", {textContent:say("Click a track on the plan.", "Klikněte v plánku na kolej.", "Klicken Sie im Gleisplan auf ein Gleis.")}),
          trackSelect(this.p, v.sensors, s => { this.picking = false; add(s); }), html("button", {type:"button", textContent:say("Cancel", "Zrušit", "Abbrechen"), onclick:() => this.stopPicking()}))
          : html("button", {type:"button", onclick:() => { this.picking = {take:u => { if (!u.sensor) return toast(say("This track has no sensor.", "Tahle kolej nemá snímač.", "Dieses Gleis hat keinen Melder.")); this.picking = false; add(u.sensor); this.showProperties(); }}; this.showProperties(); }}, icon("plus"), say("Track", "Kolej", "Gleis")));
        d.push(box);
      }
      if (!v.sensors.length) d.push(html("p", {className:"error", textContent:say("Without a track the switch can be moved even under a train.", "Bez koleje půjde výhybka přestavit i pod vlakem.", "Ohne Gleis lässt sich die Weiche auch unter einem Zug stellen.")}));
      d.push(html("button", {type:"button", textContent:say("Add a second symbol", "Přidat druhou značku", "Zweites Symbol hinzufügen"), title:say("For a crossover with one address", "Pro kolejovou spojku se společnou adresou", "Für eine Gleisverbindung mit einer Adresse"),
        onclick:() => { const i = this.sel.i; this.setTool("switch"); this.addTo = i; }}));
      deleteButton();
    } else {
      heading(say("Label", "Text", "Beschriftung"));
      input(say("Text", "Text", "Text"), v.text, t => t ? this.change(() => v.text = t) : reject(say("Fill in the text.", "Vyplňte text.", "Geben Sie den Text ein.")), {maxLength:60});
      const c = html("select", {onchange:e => this.change(() => v.kind = e.target.value)},
        ...[["station", say("Name of a station", "Název stanice", "Name eines Bahnhofs")], ["track", say("Number of a track (in its axis)", "Číslo koleje (v ose koleje)", "Gleisnummer (in der Gleisachse)")], ["direction", say("Direction, small letters", "Směr, malé písmo", "Richtung, kleine Schrift")]].map(([value, textContent]) => html("option", {value, textContent, selected:v.kind === value})));
      d.push(html("label", {}, say("Kind", "Druh", "Art"), c));
      deleteButton();
    }
    if (v) d.splice(1, 0, this.mistakeList);
    f.replaceChildren(...d);
    this.showMistakes();
  }
}

$("#edit").onclick = () => { editor = new Editor(); showView(); };
addEventListener("keydown", e => {
  if (!editor || e.target.closest("input:not([type=checkbox]),select")) return;
  const m = e.metaKey || e.ctrlKey, k = e.key.toLowerCase();
  if (m && k === "z") { e.preventDefault(); e.shiftKey ? editor.step(editor.redoStack, editor.undoStack) : editor.step(editor.undoStack, editor.redoStack); }
  else if (m && k === "y") { e.preventDefault(); editor.step(editor.redoStack, editor.undoStack); }
  else if (e.key === "Enter" && editor.drawing) editor.finish();
  else if (e.key === "Escape") { if (editor.drawing) { editor.drawing = null; editor.drawCanvas(); refresh(); } else if (editor.picking) editor.stopPicking(); else editor.setTool("select"); }
  else if (e.key === "Delete" || e.key === "Backspace") editor.deleteSelected();
  else if (k === "r" && !m && !e.altKey) editor.turn();
});

/// Other locomotives that go in the same train with this one, see controller/coupling.rs
function couplingChoice(address) {
  const leader = address === null ? null : leaderOf(address), box = html("div", {className:"coupling"});
  const own = plan.locomotives.find(l => l.address === address), all = copy(own && own.helpers || []);
  const free = () => plan.locomotives.filter(l => l.address !== address && !(l.helpers || []).length && [null, address].includes(leaderOf(l.address)) && !all.some(h => h.address === l.address))
    .sort((a, b) => a.name.localeCompare(b.name, LOCALE));
  const check = (name, h, key) => html("label", {className:"inline"}, html("input", {type:"checkbox", checked:!!h[key], onchange:e => { if (e.target.checked) h[key] = true; else delete h[key]; }}), name);
  const draw = () => {
    const others = free(), add = html("select", {ariaLabel:say("Couple a locomotive", "Přivěsit lokomotivu", "Lok kuppeln"), onchange:() => { all.push({address:others[add.selectedIndex - 1].address, functions:true}); draw(); }},
      html("option", {textContent:say("Couple a locomotive…", "Přivěsit lokomotivu…", "Lok kuppeln…"), selected:true}), ...others.map(l => html("option", {textContent:`${l.name} (${shownAddress(l.address)})`})));
    box.replaceChildren(html("h4", {textContent:say("Several locomotives in one train", "Více lokomotiv v jednom vlaku", "Mehrere Loks in einem Zug")}),
      ...(leader !== null ? [html("p", {textContent:say(`It is coupled to ${locoName(leader)}, which leads the train.`, `Je přivěšená k ${locoName(leader)}, která vlak vede.`, `Sie ist an ${locoName(leader)} gekuppelt, diese führt den Zug.`)})] : [
        ...all.map((h, i) => html("div", {className:"step"}, html("b", {textContent:locoName(h.address)}),
          check(say("turned round", "otočená opačně", "umgedreht"), h, "reversed"), check(say("same functions", "stejné funkce", "gleiche Funktionen"), h, "functions"),
          html("label", {className:"inline"}, say("speed %", "rychlost %", "Tempo %"), html("input", {type:"number", min:50, max:150, required:true, value:h.speed ?? 100, onchange:e => { h.speed = +e.target.value; }})),
          iconButton("close", say("Uncouple", "Odvěsit", "Abkuppeln"), () => { all.splice(i, 1); draw(); }, {ariaLabel:`${say("Uncouple", "Odvěsit", "Abkuppeln")}: ${locoName(h.address)}`}))),
        ...(all.length ? [html("p", {textContent:say("They go together: speed, direction and stops. If one is faster, change its speed.", "Jedou společně: rychlost, směr i zastavení. Když je některá rychlejší, upravte její rychlost.", "Sie fahren gemeinsam: Tempo, Richtung und Halt. Ist eine schneller, ändern Sie ihr Tempo.")})] : []),
        ...(others.length ? [add] : [])]));
  };
  draw();
  return {box, get:() => leader === null ? all : []};
}

/// Notes about the model, nothing else depends on them
function modelDetails(details = {}) {
  const fields = [["class", say("Class and number", "Řada a číslo", "Baureihe und Nummer")], ["operator", say("Operator", "Dopravce", "Bahngesellschaft")], ["epoch", say("Epoch", "Epocha", "Epoche")],
    ["manufacturer", say("Manufacturer", "Výrobce", "Hersteller")], ["catalog_number", say("Catalog number", "Katalogové číslo", "Artikelnummer")]].map(([key, name]) => [key, ...field(name, details[key], null, {maxLength:60})]);
  const note = html("textarea", {value:details.note || "", rows:3, maxLength:1000});
  return {box:[html("div", {className:"fields two"}, ...fields.map(f => f[1])), html("label", {}, say("Note", "Poznámka", "Notiz"), note)],
  get:() => Object.fromEntries([...fields.map(([key, , e]) => [key, e.value.trim()]), ["note", note.value.trim()]].filter(f => f[1]))};
}

/// Parts of a form with tabs above them, `all` are [name, contents]. A wrong value in a hidden part shows that part.
function formTabs(all) {
  const tabs = html("div", {className:"tabs", role:"tablist"}), pages = all.map(([name, contents], i) => {
    const tab = html("button", {type:"button", role:"tab", id:`form-tab-${i}`, textContent:name, onclick:() => show(i)});
    tab.setAttribute("aria-controls", `form-page-${i}`);
    tabs.append(tab);
    const page = html("div", {className:"page", role:"tabpanel", id:`form-page-${i}`}, ...contents);
    page.setAttribute("aria-labelledby", tab.id);
    page.addEventListener("invalid", () => { if (page.hidden) show(i); }, true);
    return page;
  });
  const show = now => pages.forEach((p, i) => { p.hidden = i !== now; tabs.children[i].setAttribute("aria-selected", i === now); });
  show(0);
  return [tabs, html("div", {className:"pages"}, ...pages)];
}

/// From the form of a vehicle to its decoder. `store` saves what has been changed there and returns the address, null = not saved.
async function openProgramming(form, address, store) {
  if (store) {
    if (!form.reportValidity()) return;
    address = await store();
    if (address === null) return;
  } else $("#dialog").close();
  openDecoder(address);
}

/// Adds (address null) or edits a locomotive
function editLoco(address, draft = {}) {
  const v = plan.locomotives.find(l => l.address === address), o = $("#dialog");
  const [nameLabel, name] = field(say("Name", "Jméno", "Name"), v ? v.name : draft.name, null, {maxLength:60, required:true});
  // only the Central Station 2 and 3 know other decoders than DCC
  const kinds = state.protocols || address !== null && !isDcc(address), first = address ?? (draft.address || null);
  const [addressLabel, addr] = field(kinds ? say("Address", "Adresa", "Adresse") : say("DCC address", "DCC adresa", "DCC-Adresse"), first && first - protocolOf(first)[1], null, {type:"number", min:1, required:true});
  const protocol = html("select", {onchange:() => follow()}, ...PROTOCOLS.map(p => html("option", {textContent:p[0], selected:p === protocolOf(first)})));
  const reader = address !== null || isDemo ? null : decoderReader(addr), programming = html("button", {type:"button", className:"open-decoder", textContent:say("Programming…", "Programování…", "Programmierung…")});
  const follow = () => {
    const [name, , last] = PROTOCOLS[protocol.selectedIndex];
    addr.max = last;
    addressLabel.title = name === "mfx" ? say("The number that the Central Station has given it (SID). Reading from the command station fills it in.", "Číslo, které jí přidělila Central Station (SID). Vyplní ho načtení z centrály.", "Die Nummer, die ihr die Central Station gegeben hat (SID). Das Lesen aus der Zentrale trägt sie ein.") : "";
    programming.hidden = name !== "DCC";
    if (reader) reader.hidden = name !== "DCC";
  };
  follow();
  const [numberLabel, number] = field(say("Train number", "Číslo vlaku", "Zugnummer"), v && v.train_number || "", null, {maxLength:20});
  numberLabel.title = say("The plan and the departure board show it instead of the name", "Plánek a odjezdová tabule ho ukazují místo jména", "Gleisplan und Abfahrtstafel zeigen sie statt des Namens");
  const names = html("div", {className:"fields names"}), fnFields = [];
  fillFunctions(names, v ? v.functions : NO_FUNCTIONS, i => {
    const [label, input] = field(`F${i}`, v ? v.functions[i] : i ? "" : say("Lights", "Světla", "Licht"), null, {maxLength:60});
    fnFields.push(input);
    return label;
  });
  const error = html("p", {className:"error"}), picture = pictureChoice(address, error), coupling = couplingChoice(address), details = modelDetails(v && v.details), driving = driveChoice(address), service = v && serviceBox(address);
  const save = async (onChange, now) => {
    const p = JSON.parse(JSON.stringify(plan));
    onChange(p);
    const e = await savePlan(p) || now && await picture.save(now);
    if (e) error.textContent = say("Not saved: ", "Neuloženo: ", "Nicht gespeichert: ") + e; else o.close();
    return !e;
  };
  const entered = () => {
    const functions = fnFields.map(x => x.value.trim());
    // older versions can open the plan when only F0-F8 have names
    while (functions.length > 9 && !functions[functions.length - 1]) functions.pop();
    const n = {address:+addr.value + PROTOCOLS[protocol.selectedIndex][1], name:name.value.trim(), functions}, helpers = coupling.get();
    if (number.value.trim()) n.train_number = number.value.trim();
    if (helpers.length) n.helpers = helpers;
    if (Object.keys(details.get()).length) n.details = details.get();
    if (driving.get()) n.drive = driving.get();
    return n;
  };
  const store = async () => {
    const n = entered();
    if (service && !await service.addWork()) return null;
    const saved = await save(p => {
      const i = p.locomotives.findIndex(l => l.address === address);
      if (i < 0) p.locomotives.push(n); else p.locomotives[i] = n;
      for (const t of p.trains) if (t.address === address) t.address = n.address;
      for (const h of p.locomotives.flatMap(l => l.helpers || [])) if (h.address === address) h.address = n.address;
      for (const w of p.wagons || []) if (address !== null && w.locomotive === address) w.locomotive = n.address;
      for (const r of p.rules || []) {
        if (r.train === address) r.train = n.address;
        for (const s of r.steps) if (s.kind === "function" && s.address === address) s.address = n.address;
      }
    }, n.address);
    if (saved) toast(say(`The locomotive ${n.name} is saved.`, `Lokomotiva ${n.name} je uložená.`, `Die Lok ${n.name} ist gespeichert.`));
    return saved ? n.address : null;
  };
  const before = JSON.stringify(entered());
  const program = () => openProgramming(f, address, picture.changed() || before !== JSON.stringify(entered()) || service.written() ? store : null);
  programming.onclick = program;
  const listed = address !== null || !state.protocols ? null : stationReader((a, called) => {
    name.value = called; protocol.selectedIndex = PROTOCOLS.indexOf(protocolOf(a)); addr.value = a - protocolOf(a)[1]; follow();
  });
  const f = html("form", {onsubmit:e => { e.preventDefault(); store(); }}, html("div", {className:"head"}, picture.img, html("div", {}, html("h3", {textContent:v ? v.name : say("New locomotive", "Nová lokomotiva", "Neue Lok")}), ...(v ? [html("p", {textContent:isDcc(address) ? say(`DCC address ${address}`, `DCC adresa ${address}`, `DCC-Adresse ${address}`) : say(`Address ${shownAddress(address)}`, `Adresa ${shownAddress(address)}`, `Adresse ${shownAddress(address)}`)})] : []))),
    ...formTabs([
      [say("Locomotive", "Lokomotiva", "Lok"), [...(v ? [] : [vehicleKind(false, name, addr)]), ...(listed ? [listed] : []), nameLabel, html("div", {className:kinds ? "fields" : "fields two"}, ...(kinds ? [html("label", {}, say("Decoder", "Dekodér", "Decoder"), protocol)] : []), addressLabel, numberLabel), ...(reader ? [reader] : []), picture.box, coupling.box]],
      [say("Driving", "Jízda", "Fahrt"), [driving.box]],
      [say("Functions", "Funkce", "Funktionen"), [html("p", {textContent:say("Names of functions, empty ones stay as F1, F2…", "Popisky funkcí, prázdné zůstanou jen jako F1, F2…", "Namen der Funktionen, leere bleiben F1, F2…")}), names]],
      [say("Model", "Model", "Modell"), details.box],
      ...(service ? [[say("Maintenance", "Údržba", "Instandhaltung"), [service.box]]] : []),
    ]),
    html("div", {className:"actions"}, error,
      ...(v ? [html("button", {type:"button", className:"danger", textContent:say("Delete from the list", "Smazat ze seznamu", "Aus der Liste löschen"), onclick:async () => {
        await command(`release ${address}`, true);
        save(p => {
          p.locomotives = p.locomotives.filter(l => l.address !== address);
          p.trains = p.trains.filter(t => t.address !== address);
          for (const l of p.locomotives) if (l.helpers) l.helpers = l.helpers.filter(h => h.address !== address);
          for (const w of p.wagons || []) if (w.locomotive === address) delete w.locomotive;
        });
      }})] : []),
      ...(v && !isDemo ? [programming] : []),
      html("button", {type:"button", textContent:say("Cancel", "Zrušit", "Abbrechen"), onclick:() => o.close()}),
      html("button", {className:"primary", textContent:say("Save", "Uložit", "Speichern")})));
  f.className = "vehicle"; name.autofocus = !v;
  o.replaceChildren(f);
  if (!o.open) o.showModal();
}

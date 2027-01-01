"use strict";
// Arrows beside a line: the direction in which a train is going to ride there, or for which the line
// is open. They follow the set routes and the consent; a click on one turns a line that has a consent.

const ARROW = {idle:"M-13 0L-5 -6V-2H5V-6L13 0L5 6V2H-5V6Z", set:"M-13 -2.5H2V-7L13 0L2 7V2.5H-13Z"};
const BESIDE = 15;                                   // how far from its track an arrow is drawn
let arrowViews = [], arrowKey = null;

/// The line on both sides of the point, up to the nearest switches: its points in order and how far
/// from its beginning the point lies. null = no track is there.
function lineAt(p, at) {
  const lines = p.sections.flatMap(u => u.lines), symbols = p.switches.flatMap(v => v.symbols);
  let near = SNAP, start = null;
  for (const c of lines) c.slice(1).forEach((b, k) => {
    const q = nearestOn(at, c[k], b), gap = gapOf(q, at);
    if (gap < near && gapOf(c[k], b)) { near = gap; start = {c, k, q}; }
  });
  if (!start) return null;
  const walk = forward => {
    const points = [], seen = new Set();
    let {c, k, q:from} = start, step = forward ? 1 : -1, i = forward ? k + 1 : k;
    while (true) {
      const to = c[i], on = symbols.map(m => nearestOn([m.x, m.y], from, to)).filter((q, n) => gapOf(q, [symbols[n].x, symbols[n].y]) <= MEET);
      if (on.length) return [...points, on.reduce((a, q) => gapOf(q, from) < gapOf(a, from) ? q : a)];
      points.push(from = to);
      if (c[i += step]) continue;
      // the next track goes on from here, unless the line ends at a switch
      seen.add(c);
      if (symbols.some(m => legEnds(m).some(l => gapOf(l, to) <= MEET))) return points;
      const next = lines.flatMap(o => o === c ? [] : [[o, 1], [o, -1]].filter(([o, s]) => gapOf(s > 0 ? o[0] : o[o.length - 1], to) <= MEET));
      if (next.length !== 1 || seen.has(next[0][0])) return points;
      [c, step] = next[0]; i = step > 0 ? 0 : c.length - 1;
    }
  };
  const back = walk(false).reverse(), way = [...back, start.q, ...walk(true)];
  return {way, pos:back.reduce((sum, b, i) => sum + gapOf(b, way[i + 1]), 0), at:start.q, along:[start.c[start.k], start.c[start.k + 1]]};
}
/// Which way a route leads over the line: 1 = from its beginning, -1 = back, 0 = it does not go there;
/// and how far from the arrow
function leadsOver({way, pos}, lines) {
  let best = [0, Infinity], passed = 0;
  way.slice(1).forEach((v, i) => {
    const u = way[i], long = gapOf(u, v), d = [(v[0] - u[0]) / long, (v[1] - u[1]) / long];
    if (long) for (const c of lines) c.slice(1).forEach((b, k) => {
      const [[s, x], [t, y]] = [c[k], b].map(e => [(e[0] - u[0]) * d[0] + (e[1] - u[1]) * d[1], Math.abs((e[0] - u[0]) * d[1] - (e[1] - u[1]) * d[0])]);
      const from = Math.max(0, Math.min(s, t)), to = Math.min(long, Math.max(s, t));
      if (Math.max(x, y) > 2 || to - from < 5) return;
      const gap = Math.max(0, passed + from - pos, pos - passed - to);
      if (gap < best[1]) best = [Math.sign(t - s), gap];
    });
    passed += long;
  });
  return best;
}

const consents = i => !editor && !!state && !!state.arrows[i];
function drawArrows(p, s) {
  arrowKey = null;
  arrowViews = (p.arrows || []).map((a, i) => {
    const line = lineAt(p, [a.x, a.y]), g = svg("g", {class:"arrow", "data-list":"arrows", "data-i":i}, s), title = svg("title", {}, g);
    let [dx, dy] = line ? [line.along[1][0] - line.along[0][0], line.along[1][1] - line.along[0][1]] : [1, 0];
    const long = Math.hypot(dx, dy), side = (dx < 0 || !dx && dy < 0 ? -1 : 1) * (a.other_side ? -1 : 1) * BESIDE / long;
    // above a horizontal track, on the right of a vertical one
    g.setAttribute("transform", `translate(${(line ? line.at[0] : a.x) + dy * side} ${(line ? line.at[1] : a.y) - dx * side}) rotate(${Math.atan2(dy, dx) * 180 / Math.PI})`);
    svg("rect", {class:"touch", x:-16, y:-9, width:32, height:18}, g);
    g.onclick = () => { if (consents(i) && !timetable) command(`turn-line ${i}`); };
    return {line, g, title, shape:svg("path", {}, g)};
  });
}
/// `held` = parts of routes that are still locked, in the direction of the ride
function refreshArrows(held) {
  if (!arrowViews.length) return;
  const states = arrowViews.map(({line}, i) => {
    let best = [0, Infinity, false, true];
    const consent = !editor && state && state.arrows[i];
    if (!line) return best;
    for (const p of held) { const [way, gap] = leadsOver(line, p.lines); if (way && gap < best[1]) best = [way, gap, p.phase === "broken", true]; }
    // without a route it has the direction of the consent, blue when a train is there
    if (!best[0] && consent) { const [a, b] = line.along; best = [Math.sign((b[0] - a[0]) * consent[0] + (b[1] - a[1]) * consent[1]), 0, false, consent[2], consent[2]]; }
    return best;
  });
  const chosen = arrowViews.map(({g}) => !!editor && editor.isSelected(g)), key = JSON.stringify([states.map(([way, , broken, set, busy]) => [way, broken, set, busy]), chosen, !editor && state ? Object.keys(state.arrows) : []]);
  if (key === arrowKey) return;
  arrowKey = key;
  arrowViews.forEach(({g, title, shape}, i) => {
    const [way, , broken, set, busy] = states[i];
    shape.setAttribute("d", way ? ARROW.set : ARROW.idle);
    shape.setAttribute("transform", way < 0 ? "rotate(180)" : "");
    g.setAttribute("class", `arrow${way && set ? " set" : ""}${way && !set ? " open" : ""}${busy ? " busy" : ""}${broken ? " broken" : ""}${chosen[i] ? " selected" : ""}${consents(i) ? " turns" : ""}`);
    text(title, consents(i) ? say("The line is open for this direction. A click turns it", "Trať má souhlas pro tento směr. Kliknutí ho otočí", "Die Strecke hat die Erlaubnis für diese Richtung. Ein Klick wechselt sie") : way && !set ? say("The line is open for this direction", "Trať má souhlas pro tento směr", "Die Strecke hat die Erlaubnis für diese Richtung") : way ? say("A train route is set over the line in this direction", "Na trati je postavená jízdní cesta tímto směrem", "Auf der Strecke ist eine Fahrstraße in diese Richtung eingestellt") : say("No train route is set over the line", "Na trati není postavená žádná jízdní cesta", "Auf der Strecke ist keine Fahrstraße eingestellt"));
  });
}

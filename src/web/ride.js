"use strict";
// A small train that runs along the way of the timetable or journey being edited, much
// faster than the real one: it brakes at stops, waits there and goes back where it should.

const FULL = 1000, PUSH = 900;                       // speed at 100 % and acceleration, in units of the plan
const LOCO = 20, CAR = 16, GAP = 3, CARS = 3, LENGTH = LOCO + CARS * (CAR + GAP);
let ride = null;

const gap = (a, b) => Math.hypot(a[0] - b[0], a[1] - b[1]);

/// Points along the way with their distance from the start. A track may continue
/// elsewhere on the plan; such a jump has no length.
class Path {
  constructor() { this.points = []; this.length = 0; }
  add(line) {
    line.forEach((p, i) => {
      const last = this.points[this.points.length - 1], jump = !last || !i && gap(last.p, p) > 12;
      const step = jump ? 0 : gap(last.p, p);
      if (!jump && !step) return;
      this.length += step;
      this.points.push({p, at:this.length, jump});
    });
    return this;
  }
  at(i, s) {
    const a = this.points[i - 1], b = this.points[i], t = (s - a.at) / (b.at - a.at || 1);
    return [a.p[0] + (b.p[0] - a.p[0]) * t, a.p[1] + (b.p[1] - a.p[1]) * t];
  }
  /// Lines between two distances
  cut(from, to) {
    const out = [];
    this.points.forEach((b, i) => {
      if (!i || b.jump || b.at <= from || this.points[i - 1].at >= to) return;
      const a = this.points[i - 1], start = a.at < from ? this.at(i, from) : a.p, end = b.at > to ? this.at(i, to) : b.p;
      const last = out[out.length - 1];
      if (last && last[last.length - 1] === start) last.push(end); else out.push([start, end]);
    });
    return out;
  }
  /// Distance of the place nearest to the point, if it lies on the way
  find(point) {
    let best = null;
    this.points.forEach((b, i) => {
      if (!i || b.jump) return;
      const a = this.points[i - 1], dx = b.p[0] - a.p[0], dy = b.p[1] - a.p[1];
      const t = Math.max(0, Math.min(1, ((point[0] - a.p[0]) * dx + (point[1] - a.p[1]) * dy) / (dx * dx + dy * dy || 1)));
      const d = Math.hypot(a.p[0] + t * dx - point[0], a.p[1] + t * dy - point[1]);
      if (d < 8 && (!best || d < best[0])) best = [d, a.at + t * (b.at - a.at)];
    });
    return best && best[1];
  }
}
const pathOf = lines => lines.reduce((p, line) => p.add(line), new Path());
/// The line of the section on which the point lies
function lineWith(section, point) {
  const {lines} = plan.sections[section];
  return lines.map(l => pathOf([l])).find(p => p.find(point) !== null) || pathOf(lines);
}

/// Rides from one stop to the next: the way, where it starts and ends, sections with full
/// speed. The way is a circle, unless the section where it begins is given.
function legs(moves, section) {
  const out = [];
  let list = [];
  for (const [route, stop, forward] of moves) {
    list.push(routes[route]);
    if (stop !== null) { out.push({list, stop, forward}); list = []; }
  }
  const arrival = leg => { const parts = leg.list[leg.list.length - 1].parts; return pathOf(parts[parts.length - 1].lines); };
  return out.map((leg, i) => {
    // the train stands on the track to which the previous ride leads
    const first = leg.list[0].parts[0].lines[0][0];
    const track = !i && section !== undefined ? lineWith(section, first) : arrival(out[(i + out.length - 1) % out.length]);
    const exit = track.find(first) ?? track.length, ahead = exit > track.length / 2;
    const standing = ahead ? track.cut(0, exit) : track.cut(exit, track.length).reverse().map(l => l.slice().reverse());
    // both rides meet in the middle of the track
    const path = pathOf(standing), fast = [], start = Math.min(track.length / 2, path.length);
    for (const part of leg.list.flatMap(r => r.parts)) {
      const from = path.length;
      part.lines.forEach(l => path.add(l));
      if (!plan.sections[part.section].slow && !part.switches.length) fast.push([from, path.length, part.section]);
    }
    const last = arrival(leg).length;
    if (fast.length && fast[fast.length - 1][1] === path.length) fast.pop();
    return {path, fast, start, end:Math.max(start, path.length - last / 2), stop:leg.stop, forward:leg.forward};
  });
}

/// Starts the train, or lets it go on if only times and speeds have changed
function showRide(moves, train, section) {
  const key = JSON.stringify([moves, section]);
  if (ride && ride.key === key) { ride.train = train; return; }
  hideRide();
  if (!moves || !moves.length || matchMedia("(prefers-reduced-motion: reduce)").matches) return;
  const g = svg("g", {class:"ride"}, canvas), all = legs(moves, section);
  ride = {key, train, all, g, circle:section === undefined, cars:svg("path", {class:"cars"}, g), loco:svg("path", {class:"loco"}, g), leg:0, at:all[0].start, speed:0, wait:.6, last:null};
  const mine = ride, frame = now => { if (ride === mine) { moveRide(now); requestAnimationFrame(frame); } };
  requestAnimationFrame(frame);
}
function hideRide() {
  if (ride) ride.g.remove();
  ride = null;
}
function moveRide(now) {
  const r = ride, dt = Math.min(.05, (now - (r.last ?? now)) / 1000);
  let leg = r.all[r.leg];
  r.last = now;
  if (r.wait > 0) r.wait -= dt;
  else {
    const fast = leg.fast.find(([a, b]) => r.at >= a && r.at < b), percent = fast ? sectionSpeed(plan.sections[fast[2]], r.train.address, r.train) : r.train.station_speed;
    const left = leg.end - r.at, limit = Math.min(FULL * percent / 100, Math.sqrt(2 * PUSH * Math.max(left, 0)) + 8);
    r.speed = Math.min(limit, r.speed + PUSH * dt);
    r.at += r.speed * dt;
    if (r.at >= leg.end) {
      const stop = r.train.stops[leg.stop];
      r.leg = (r.leg + 1) % r.all.length; r.speed = 0;
      r.wait = Math.max(.25, Math.min(1.2, (stop ? stop.wait : 0) / 10));
      if (!r.leg && !r.circle) r.wait = 1.5;
      leg = r.all[r.leg]; r.at = leg.start;
    }
  }
  // the locomotive is in front, or pushes the train
  const front = r.at + LENGTH / 2, rear = r.at - LENGTH / 2;
  const cars = Array.from({length:CARS}, (_, i) => leg.forward ? rear + i * (CAR + GAP) : front - CAR - i * (CAR + GAP));
  r.cars.setAttribute("d", cars.map(s => linesPath(leg.path.cut(s, s + CAR))).join(""));
  r.loco.setAttribute("d", linesPath(leg.forward ? leg.path.cut(front - LOCO, front) : leg.path.cut(rear, rear + LOCO)));
}

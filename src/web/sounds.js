"use strict";
// Short sounds: a relay clicks when a switch, a signal or a bridge moves, two tones warn of a
// fault or a lost connection, a bell rings when a station offers a train. They are made here, there are no files with them.

const sounds = {on:(passed.get("sounds") || (document.cookie.match(/(?:^|; )sounds=(\w+)/) || [])[1]) !== "off", heard:null, last:0, context:null};

/// Browsers allow sounds only after the first click
function soundContext() {
  const Context = window.AudioContext || window.webkitAudioContext;
  if (!sounds.context && Context) sounds.context = new Context();
  if (sounds.context && sounds.context.state === "suspended") sounds.context.resume().catch(() => {});
  return sounds.context;
}
addEventListener("pointerdown", () => { if (sounds.on) soundContext(); }, {capture:true});

/// One contact of a relay: a very short noise and a knock of the armature
function contact(c, at, pitch, volume) {
  const long = Math.ceil(c.sampleRate * .03), buffer = c.createBuffer(1, long, c.sampleRate), data = buffer.getChannelData(0);
  for (let i = 0; i < long; i++) data[i] = (Math.random() * 2 - 1) * Math.exp(-i / long * 7);
  const noise = c.createBufferSource(), band = c.createBiquadFilter(), level = c.createGain();
  noise.buffer = buffer; band.type = "bandpass"; band.frequency.value = pitch; band.Q.value = 1.2; level.gain.value = volume;
  noise.connect(band).connect(level).connect(c.destination); noise.start(at);
  tone(c, at, 170, .03, volume * .35);
}
function tone(c, at, pitch, long, volume) {
  const wave = c.createOscillator(), level = c.createGain();
  wave.frequency.value = pitch;
  level.gain.setValueAtTime(0, at); level.gain.linearRampToValueAtTime(volume, at + .004); level.gain.exponentialRampToValueAtTime(.0001, at + long);
  wave.connect(level).connect(c.destination); wave.start(at); wave.stop(at + long + .01);
}
const SOUNDS = {
  move:(c, t) => { contact(c, t, 2300, .5); contact(c, t + .06, 1700, .35); contact(c, t + .17, 2800, .25); },
  signal:(c, t) => { contact(c, t, 3000, .3); contact(c, t + .035, 2400, .15); },
  offer:(c, t) => { for (const at of [0, .24]) { tone(c, t + at, 1320, .5, .1); tone(c, t + at, 2640, .25, .03); } },
  fault:(c, t) => { tone(c, t, 660, .22, .16); tone(c, t + .2, 495, .35, .16); },
};
function playSound(name) {
  const c = sounds.on && soundContext(), now = Date.now();
  // many changes at once are one sound
  if (!c || c.state !== "running" || name !== "fault" && name !== "offer" && now - sounds.last < 90) return;
  sounds.last = now;
  SOUNDS[name](c, c.currentTime + .005);
}

/// Compares the state with the one before; what was not known does not count as a change
function hearChanges(alive) {
  const now = {version, switches:{...state.lastSwitches, ...state.switches}, aspects:state.aspects, moving:state.turntables.map(t => !!t && t[2] === true),
    faults:state.automation.trains.filter(t => t.stage === "faulty").length + Object.values(state.contacts).filter(c => c[1]).length, lost:!alive || !state.connected, offers:offersNow()};
  const before = sounds.heard;
  sounds.heard = now;
  if (!before) return;
  // while the blades move, their contacts know no position
  for (const a in state.contacts) now.switches[a] ??= before.switches[a];
  if (now.faults > before.faults || now.lost && !before.lost) return playSound("fault");
  if (now.lost || before.lost || now.version !== before.version) return;
  if (now.offers.some(o => !before.offers.includes(o))) return playSound("offer");
  if (document.hidden) return;
  const known = x => x !== undefined && x !== null, changed = (a, b) => Object.keys(a).some(k => known(a[k]) && known(b[k]) && a[k] !== b[k]);
  if (changed(now.switches, before.switches) || changed(now.moving, before.moving)) playSound("move");
  // nobody has to know a signal before it is cleared for the first time
  else if (changed(now.aspects, before.aspects) || Object.keys(now.aspects).some(k => allows(now.aspects[k] ?? undefined) && !known(before.aspects[k]))) playSound("signal");
}

function setSounds(on) {
  sounds.on = $("#sounds").checked = on;
  document.cookie = `sounds=${on ? "on" : "off"}; path=/; max-age=31536000; SameSite=Strict`;
  if (window.hasBoard) window.ipc.postMessage(`sounds ${on ? "on" : "off"}`);
}
$("#sounds").onchange = e => { setSounds(e.target.checked); playSound("move"); };
setSounds(sounds.on);

// Records the promo of the website in the simulator and makes its pictures (docs/images/LANGUAGE):
//   PLAYWRIGHT=path/to/playwright-core node tools/promo/record.mjs en|cs|de [scene…]
// Needs a built program (cargo build), Google Chrome, ffmpeg and ImageMagick. With scenes given it
// records only those and takes the others from the last time. Record one language after another:
// a busy computer gives a jerky picture.
import {spawn, execFileSync} from 'node:child_process';
import {createRequire} from 'node:module';
import fs from 'node:fs';
import {fileURLToPath} from 'node:url';
const {chromium} = createRequire(import.meta.url)(process.env.PLAYWRIGHT || 'playwright-core');
const [lang = 'en', ...only] = process.argv.slice(2);
const ROOT = fileURLToPath(new URL('../..', import.meta.url));
const HERE = `${ROOT}/target/promo`, OUT = `${ROOT}/docs/images/${lang}`;
const SCENES = ['intro', 'stops', 'timetable', 'send', 'route', 'hand', 'looks', 'draw', 'decoder', 'end'];
const I = ['en', 'cs', 'de'].indexOf(lang), PORT = 8180 + I, URL_ = `http://127.0.0.1:${PORT}/`;
if (I < 0 || only.some(n => !SCENES.includes(n) && n !== 'pictures')) throw new Error('unknown language or scene');
const say = (...t) => t[I];
const W = 1920, H = 1200, BAR = 120, Z = 1.5;
const logo = fs.readFileSync(`${ROOT}/tools/icon.svg`, 'utf8');
const stage = `<!DOCTYPE html><meta charset="utf-8"><style>
*{box-sizing:border-box}body{margin:0;background:#000;color:#fff;overflow:hidden;font-family:ui-rounded,"SF Pro Rounded",system-ui,sans-serif}
#caption{height:${BAR}px;display:grid;place-items:center;font-size:52px;font-weight:600;letter-spacing:-.5px;transition:opacity .25s}
#caption em{font-style:normal;color:#ff5200}
iframe{display:block;border:0;width:${W / Z}px;height:${(H - BAR) / Z}px;zoom:${Z}}
#cursor{position:fixed;left:0;top:0;width:44px;height:44px;z-index:5;pointer-events:none;filter:drop-shadow(0 2px 3px #0009)}
#ring{position:fixed;width:64px;height:64px;margin:-32px;border:5px solid #ff5200;border-radius:50%;opacity:0;z-index:4;pointer-events:none}
#card{position:fixed;inset:0;z-index:9;background:#0d0f11;display:grid;place-content:center;justify-items:center;gap:26px;text-align:center}
#card svg{width:330px;height:330px}#card b{font-size:112px;font-weight:700;letter-spacing:-2px;line-height:1}#card span{font-size:46px;color:#c9ced2}#card i{font-style:normal;font-size:38px;color:#ff7433}
#beat{position:fixed;right:0;bottom:0;width:2px;height:2px;z-index:10}
#card[hidden]{display:none}
#card path{stroke-dasharray:100 100}
#card.in rect{animation:a .4s backwards}#card.in .p0{animation:lay .6s .2s backwards}#card.in .p1{animation:lay .55s .6s backwards}#card.in circle{animation:a .3s .5s backwards}
#card.in b{animation:up .5s .8s backwards}#card.in span{animation:up .5s 1.05s backwards}#card.in i{animation:up .5s 1.3s backwards}
@keyframes a{from{opacity:0}}@keyframes lay{from{stroke-dashoffset:100}}@keyframes up{from{opacity:0;transform:translateY(18px)}}
</style><div id="caption"></div><iframe src="/"></iframe>
<svg id="cursor" viewBox="0 0 24 24"><path d="M3 2v17l4.6-4 3 6.6 3.2-1.4-3-6.500 6.200-.5z" fill="#fff" stroke="#000" stroke-width="1.300"/></svg><div id="ring"></div><div id="card" hidden></div><i id="beat"></i>
<script>// the browser sends a frame only when something is drawn, so a dot too dark to be seen keeps changing
setInterval(() => { beat.style.background = beat.style.background ? '' : '#010101'; }, 33);</script>`;
let server, browser, page, app, cdp, frames = [], recording = false, at = [960, 700], folder;
const wait = ms => new Promise(r => setTimeout(r, ms));
async function open(look = 'jop') {
  const home = `${HERE}/home-${lang}`, plan = `${home}/plan.json`;
  fs.rmSync(home, {recursive:true, force:true}); fs.mkdirSync(home, {recursive:true});
  // the example with its names in one language, as the program itself saves it
  const names = (k, v) => typeof v === 'string' && v.split('|').length === 3 ? v.split('|')[I] : v;
  const example = JSON.parse(fs.readFileSync(`${ROOT}/src/example.json`, 'utf8'), names);
  // without the coupled locomotive the list fits under the plan
  example.locomotives = example.locomotives.filter(l => l.address !== 6); example.locomotives.forEach(l => delete l.helpers);
  fs.writeFileSync(plan, JSON.stringify(example));
  fs.mkdirSync(`${home}/plan.pictures`);
  fs.cpSync(`${ROOT}/src/example.pictures`, `${home}/plan.pictures`, {recursive:true});
  server = spawn(`${ROOT}/target/debug/hradlo`, ['--simulator', '--no-window', '--language', lang, '--port', `${PORT}`, '--plan', plan], {env:{...process.env, HOME:home}, stdio:'ignore'});
  await wait(1200);
  browser = await chromium.launch({channel:'chrome', headless:true, args:[`--window-size=${W},${H + 200}`]});
  page = await (await browser.newContext({viewport:{width:W, height:H}, locale:lang})).newPage();
  page.on('pageerror', e => console.log('page:', e.message));
  await page.context().addCookies([{name:'look', value:look, url:URL_}, {name:'sizes', value:'300-0-0-0', url:URL_}, {name:'sounds', value:'off', url:URL_}]);
  await page.route('**/*', async r => {
    const u = new URL(r.request().url());
    if (u.pathname === '/stage') return r.fulfill({contentType:'text/html', body:stage});
    if (u.pathname === '/' && r.request().resourceType() === 'document') { const o = await r.fetch(), headers = o.headers(); delete headers['x-frame-options']; delete headers['content-security-policy']; return r.fulfill({response:o, headers}); }
    return r.continue();
  });
  await page.goto(URL_ + 'stage'); await wait(3500);
  app = page.frames().find(f => f !== page.mainFrame());
  await app.evaluate(() => { const g = document.querySelector('#guide'); if (!g.hidden) g.querySelector('button:last-of-type').click(); });
  await app.evaluate(() => { if (!document.querySelector('#guide').hidden) { document.querySelector('#guide').hidden = true; } });
  await app.addStyleTag({content:'#guide,#pointer{display:none!important}#simBar{display:none!important}'});
  cdp = await page.context().newCDPSession(page);
  cdp.on('Page.screencastFrame', f => {
    if (recording) { const n = `${folder}/${String(frames.length).padStart(5, '0')}.jpg`; fs.writeFileSync(n, Buffer.from(f.data, 'base64')); frames.push([n, f.metadata.timestamp]); }
    cdp.send('Page.screencastFrameAck', {sessionId:f.sessionId}).catch(() => {});
  });
  await cdp.send('Page.startScreencast', {format:'jpeg', quality:93, maxWidth:W, maxHeight:H});
  await move(960, 500, 50); await wait(400);
}
async function close() { await browser.close(); const gone = new Promise(r => server.once('exit', r)); server.kill(); await gone; await wait(200); }
const caption = t => page.evaluate(t => { const e = document.querySelector('#caption'); e.innerHTML = '<span>' + t + '</span>'; }, t);
const card = (t, u) => page.evaluate(([l, t, u]) => { const c = document.querySelector('#card'); if (t === null) { c.hidden = true; return; } c.hidden = false; c.className = ''; c.innerHTML = l + '<b>Hradlo</b><span>' + t + '</span>' + (u ? '<i>' + u + '</i>' : ''); c.querySelectorAll('path').forEach((p, i) => { p.setAttribute('pathLength', 100); p.setAttribute('class', 'p' + i); }); c.className = 'in'; document.querySelector('#cursor').style.opacity = 0; }, [logo, t ?? null, u]);
async function move(x, y, ms = 650) {
  const [a, b] = at, t0 = Date.now();
  for (;;) { const k = Math.min(1, (Date.now() - t0) / ms), e = k < .5 ? 4 * k ** 3 : 1 - (-2 * k + 2) ** 3 / 2, X = a + (x - a) * e, Y = b + (y - b) * e;
    await Promise.all([page.mouse.move(X, Y), page.evaluate(([X, Y]) => { document.querySelector('#cursor').style.transform = `translate(${X - 5}px,${Y - 3}px)`; }, [X, Y])]);
    if (k === 1) break; await wait(8); }
  at = [x, y];
}
const middle = async s => { const r = await app.evaluate(s => { const e = sectionViews.find(v => v.u.sensor === s).g.querySelector('.hit'), q = e.getPointAtLength(e.getTotalLength() / 2).matrixTransform(e.getScreenCTM()); return [q.x, q.y]; }, s); return [r[0] * Z, r[1] * Z + BAR]; };
const place = async js => { if (typeof js === 'number') return middle(js); const r = await app.evaluate(`(() => { const e = ${js}; e.scrollIntoView({block:'nearest', inline:'nearest'}); const r = e.getBoundingClientRect(); return [r.x + r.width / 2, r.y + r.height / 2]; })()`); return [r[0] * Z, r[1] * Z + BAR]; };
async function click(js, ms) {
  const [x, y] = await place(js); await move(x, y, ms); await wait(120);
  page.evaluate(([x, y]) => { const r = document.querySelector('#ring'); r.style.left = x + 'px'; r.style.top = y + 'px'; r.animate([{opacity:1, transform:'scale(.3)'}, {opacity:0, transform:'scale(1.15)'}], {duration:450}); }, [x, y]);
  await page.mouse.click(x, y); await wait(120);
}
const signal = n => `signalViews.find(v => v.n.name === '${n}').g`;
const row = (a, what) => `trainRows.find(r => r.t ? r.t.address === ${a} : r.address === ${a}).${what}`;
const EDIT = `document.querySelector('#rowMenu .open-loco')`, PROGRAMMING = `document.querySelector('#dialog .open-decoder')`, CHOICES = `trainRows[0].tr.querySelector('.open')`;
const READ = `[...document.querySelectorAll('#decoder button')].find(b => /^(Read the settings|Přečíst nastavení|Einstellungen auslesen)/.test(b.textContent))`;
// Records what f does; speed is how many times faster it is in the promo
async function scene(name, speed, f) {
  if (only.length && !only.includes(name)) return;
  folder = `${HERE}/frames-${lang}-${name}`; fs.rmSync(folder, {recursive:true, force:true}); fs.mkdirSync(folder); frames = []; recording = true;
  while (!frames.length) await wait(5);
  const t = Date.now(); let error; try { await f(); } catch (e) { error = e; }
  const last = Date.now() / 1000; recording = false; const end = last - t / 1000;
  const list = frames.map(([n, s], i) => `file '${n}'\nduration ${((i + 1 < frames.length ? frames[i + 1][1] : Math.max(last, s + .04)) - s) / speed}`).join('\n') + `\nfile '${frames.at(-1)[0]}'\n`;
  fs.writeFileSync(`${folder}/list.txt`, list);
  execFileSync('ffmpeg', ['-v', 'error', '-y', '-f', 'concat', '-safe', '0', '-i', `${folder}/list.txt`, '-vf', `fps=30,scale=${W}:${H},format=yuv420p`, '-c:v', 'libx264', '-crf', '12', '-preset', 'veryfast', `${HERE}/${lang}-${name}.mp4`]);
  fs.rmSync(folder, {recursive:true});
  console.log(name, frames.length, 'frames', end.toFixed(1), 's →', (end / speed).toFixed(1), 's');
  if (error) throw error;
}
fs.mkdirSync(HERE, {recursive:true}); fs.mkdirSync(OUT, {recursive:true});
const need = (...n) => !only.length || n.some(x => only.includes(x));
try {
  if (need('intro', 'route', 'hand')) {
    await open();
    await scene('intro', 1, async () => { await card(say('Model railway control with advanced automation', 'Řízení kolejiště s pokročilou automatizací provozu', 'Modellbahnsteuerung mit umfangreichem Automatikbetrieb')); await wait(3300); });
    await card(null); await page.evaluate(() => document.querySelector('#cursor').style.opacity = 1);
    await caption(say('Click a <em>signal</em>, then a <em>track</em>', 'Klikněte na <em>návěstidlo</em> a na <em>kolej</em>', 'Klicken Sie auf <em>Signal</em> und <em>Gleis</em>')); await wait(500);
    await scene('route', 1, async () => {
      await wait(700); await click(signal('S-1E')); await wait(900);
      const target = await app.evaluate(() => plan.sections[routes.find(r => plan.signals[r.signal].name === 'S-1E').target].sensor);
      await click(target); await wait(2600);
    });
    await app.evaluate(() => selectStart(null));
    await caption(say('Or drive <em>by hand</em>', 'Nebo jeďte <em>ručně</em>', 'Oder fahren Sie <em>von Hand</em>')); await wait(500);
    await scene('hand', 1.5, async () => {
      await click(row(3, 'drive')); await wait(900);
      await click(`cards[3].f[0]`, 500); await wait(400);
      const [x, y] = await place('cards[3].s'), w = await app.evaluate(() => cards[3].s.getBoundingClientRect().width) * Z;
      await move(x - w / 2 + 12, y); await page.mouse.down(); await move(x + w * .12, y, 1400); await page.mouse.up(); await wait(6500);
    });
    await close();
  }
  if (need('stops')) {
    await open();
    // the page forgets the timetable of the local train, so that a new one is made
    await app.evaluate(() => { plan.trains = plan.trains.filter(t => t.address !== 4); });
    await caption(say('Click the stops <em>on the plan</em>', 'Zastávky naklikejte <em>v plánku</em>', 'Halte <em>im Gleisplan</em> anklicken')); await wait(500);
    await scene('stops', 1.5, async () => {
      await wait(500); await click(row(4, 'tr.querySelector(".open")')); await wait(500); await click(`document.querySelector('#rowMenu .open-timetable')`, 500); await wait(900);
      // after the home track the program adds the next stop by itself
      await click(2); await wait(1100); await click(10); await wait(900); await click(9); await move(960, 520, 900); await wait(8500);
    });
    await close();
  }
  if (need('timetable', 'looks', 'send')) {
    await open();
    await caption(say('Trains set their routes and <em>wait for each other</em>', 'Vlaky si samy staví cesty a <em>čekají na sebe</em>', 'Züge stellen Fahrstraßen und <em>warten aufeinander</em>')); await wait(500);
    await scene('timetable', 2.6, async () => {
      await wait(900); await click(row(3, 'toggle'), 1000); await wait(1200); await click(row(4, 'toggle'), 1000); await wait(1200); await click(row(5, 'toggle'), 1000); await move(960, 500, 900); await wait(20000);
    });
    await caption(say('Four looks from <em>real signal boxes</em>', 'Čtyři vzhledy podle <em>skutečných pultů</em>', 'Vier Ansichten wie in <em>echten Stellwerken</em>')); await wait(500);
    await scene('looks', 1, async () => {
      await wait(500); for (const l of ['desk', 'estw', 'iecc', 'jop']) { await app.evaluate(l => setLook(l), l); await wait(1500); }
    });
    await close();
  }
  if (need('send', 'draw', 'decoder')) {
    await open();
    await caption(say('Tell a train <em>where to go</em>', 'Řekněte vlaku, <em>kam má jet</em>', 'Sagen Sie dem Zug, <em>wohin er fährt</em>')); await wait(500);
    await scene('send', 1.6, async () => {
      await wait(500); await click(row(4, 'send')); await wait(1100); await click(10); await wait(5200);
      await click(`timetable.goButton`); await move(960, 500, 900); await wait(7000);
    });
    await close(); await open();
    await caption(say('Draw <em>your own</em> layout', 'Nakreslete si <em>vlastní</em> kolejiště', 'Zeichnen Sie <em>Ihre</em> Anlage')); await wait(500);
    await scene('draw', 1.7, async () => {
      await click(`document.querySelector('#more')`); await wait(500); await click(`document.querySelector('#edit')`, 500); await wait(900);
      const tool = names => click(`[...document.querySelectorAll('#tools button')].find(b => /\\+ (${names})/.test(b.textContent))`);
      const property = (kind, names) => click(`[...document.querySelectorAll('#properties ${kind}')].find(b => /^(${names})/.test(b.textContent.trim()))`);
      const point = async (x, y) => { const r = await app.evaluate(([x, y]) => { const s = document.querySelector('#plan svg'), q = new DOMPoint(x, y).matrixTransform(s.getScreenCTM()); return [q.x, q.y]; }, [x, y]); return [r[0] * Z, r[1] * Z + BAR]; };
      const draw = async (...points) => { for (const [x, y] of points) { const q = await point(x, y); await move(...q, 700); await page.mouse.click(...q); await wait(300); } };
      // a siding: its switch in the station throat, then the track from it, then the buffer stop
      await tool('Switch|Výhybka|Weiche'); await draw([250, 400]); await wait(500);
      await property('button', 'Turn the diverging|Otočit odbočku|Abzweigenden Strang'); await wait(700);
      await tool('Track|Kolej|Gleis'); await draw([250, 400], [290, 480], [680, 480]);
      await page.keyboard.press('Enter'); await wait(600);
      await property('label', 'Dead end|Kusá kolej|Stumpfgleis'); await wait(700); await draw([900, 280]); await wait(1900);
    });
    await close(); await open();
    await caption(say('Set up locomotives <em>without digging through tables</em>', 'Nastavte lokomotivu <em>bez hledání v tabulkách</em>', 'Loks einstellen, <em>ohne Tabellen zu wälzen</em>')); await wait(500);
    await scene('decoder', 1.6, async () => {
      await click(CHOICES); await wait(600); await click(EDIT); await wait(900); await click(PROGRAMMING); await wait(1300);
      await click(READ); await move(1560, 900, 700); await wait(8300);
    });
    await close();
  }
  if (need('end')) {
    await open();
    await scene('end', 1, async () => { await card(say('Free, for Windows, macOS and Linux', 'Zdarma pro Windows, macOS a Linux', 'Kostenlos für Windows, macOS und Linux'), 'hradlo-app.github.io/hradlo'); await wait(4000); });
    await close();
  }
  if (need('pictures')) await pictures();
  join();
} catch (e) {
  console.log('FAILED', e.message.slice(0, 600)); process.exitCode = 1;
  await page?.screenshot({path:`${HERE}/${lang}-failed.png`}).catch(() => {}); await browser?.close(); server?.kill();
}

async function pictures() {
  const clean = () => page.evaluate(() => { document.querySelector('#cursor').style.display = 'none'; });
  const shot = async (name, clip, width) => {
    const file = `${HERE}/${lang}-${name}.png`; await page.screenshot({path:file, clip});
    execFileSync('magick', [file, '-resize', `${width}x`, '-quality', '84', `${OUT}/${name}.webp`]);
  };
  await open(); await clean();
  for (const a of [3, 4, 5]) { await app.evaluate(`${row(a, 'toggle')}.click()`); await wait(1500); }
  await app.addStyleTag({content:'header,#panels,.bottom,#zoom{display:none!important}'}); await wait(11000);
  for (const l of ['jop', 'desk', 'estw', 'iecc']) { await app.evaluate(l => setLook(l), l); await wait(900); await shot(l, {x:0, y:BAR + 230, width:W, height:620}, 1800); }
  await close(); await open(); await clean();
  await app.evaluate(`${row(4, 'send')}.click()`); await wait(800); await page.mouse.click(...await middle(10)); await wait(1600);
  await shot('send', {x:300, y:BAR, width:1620, height:1080}, 1500);
  await close(); await open(); await clean();
  await app.evaluate(() => openDecoder(trainRows[0].t.address)); await wait(900); await app.evaluate(`${READ}.click()`); await wait(9500);
  await shot('decoder', {x:312, y:BAR, width:1296, height:1080}, 1200);
  await close();
}

// All scenes one after another with short transitions
function join() {
  const FADE = .35, files = SCENES.map(n => `${HERE}/${lang}-${n}.mp4`), missing = files.filter(f => !fs.existsSync(f));
  if (missing.length) { console.log('not joined, missing:', missing.join(' ')); return; }
  const length = f => +execFileSync('ffprobe', ['-v', 'error', '-show_entries', 'format=duration', '-of', 'csv=p=0', f]);
  let filter = '', last = '[0:v]', at = length(files[0]);
  files.slice(1).forEach((f, i) => { filter += `${last}[${i + 1}:v]xfade=transition=fade:duration=${FADE}:offset=${at - FADE}[v${i}];`; last = `[v${i}]`; at += length(f) - FADE; });
  execFileSync('ffmpeg', ['-v', 'error', '-y', ...files.flatMap(f => ['-i', f]), '-filter_complex', `${filter}${last}scale=1600:1000:flags=lanczos,format=yuv420p[o]`, '-map', '[o]', '-an',
    '-c:v', 'libx264', '-preset', 'slow', '-crf', '25', '-tune', 'animation', '-movflags', '+faststart', `${OUT}/promo.mp4`]);
  execFileSync('ffmpeg', ['-v', 'error', '-y', '-ss', '7', '-i', `${HERE}/${lang}-timetable.mp4`, '-frames:v', '1', '-vf', 'scale=1600:-1', '-q:v', '4', `${OUT}/poster.jpg`]);
  console.log('promo', at.toFixed(1), 's');
}

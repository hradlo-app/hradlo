// Makes the pictures of the guide in the simulator (docs/images/LANGUAGE), in all languages at once:
//   PLAYWRIGHT=path/to/playwright-core node tools/promo/guide.mjs [en|cs|de …] [picture…]
// Needs a built program (cargo build), Google Chrome and ImageMagick.
import {spawn, execFileSync} from 'node:child_process';
import {createRequire} from 'node:module';
import fs from 'node:fs';
import {fileURLToPath} from 'node:url';
const {chromium} = createRequire(import.meta.url)(process.env.PLAYWRIGHT || 'playwright-core');
const TOOLS = fileURLToPath(new URL('.', import.meta.url)), ROOT = fileURLToPath(new URL('../..', import.meta.url));
const LANGUAGES = ['en', 'cs', 'de'], SCALE = 1.5, W = 1100, H = 740;
const args = process.argv.slice(2), languages = args.filter(a => LANGUAGES.includes(a)), only = args.filter(a => !LANGUAGES.includes(a));
const wait = ms => new Promise(r => setTimeout(r, ms));
const asset = n => fs.readFileSync(`${ROOT}/${n}`, 'utf8');
const VERSION = asset('Cargo.toml').match(/^version = "(.+)"/m)[1];

// What the example does not have: a light, a wagon and a rule
const MORE = {
  lights:[{address:221, name:'Street lamps|Pouliční lampy|Straßenlampen', on:1080, off:360}, {address:222, name:'Station North|Stanice Sever|Bahnhof Nord'}],
  wagons:[{address:60, name:'Dining car|Jídelní vůz|Speisewagen', functions:['Lights|Osvětlení|Licht', 'Table lamps|Stolní lampičky|Tischlampen', '', '', '', '', '', '', ''], locomotive:3, automatic:[0]}],
  rules:[{name:'Evening in the North|Večer na Severu|Abend in Nord', when:{kind:'occupied', sensor:9}, train:3, from:1080, to:360,
    steps:[{kind:'light', address:222, on:true}, {kind:'wait', seconds:2}, {kind:'function', function:2, on:true}, {kind:'wait', seconds:1}, {kind:'function', function:2, on:false}]},
    {name:'All lamps|Všechny lampy|Alle Lampen', when:{kind:'button'}, steps:[{kind:'light', address:221, on:true}, {kind:'light', address:222, on:true}]}],
};

// What a new version brings, as src/updates.rs reads it from release_notes
const NEWS = [[['heading', 'New'], ['item', 'Tracks without a sensor: the editor of the plan highlights each track that has no sensor number.'], ['item', 'Key R: it turns the selected switch, signal or track in the editor.'],
  ['heading', 'Changed'], ['item', 'Switches directly next to each other connect when their legs meet.']],
  [['heading', 'Nové'], ['item', 'Koleje bez snímače: úprava plánu zvýrazní každou kolej, která nemá číslo snímače.'], ['item', 'Klávesa R: v úpravě plánu otočí vybranou výhybku, návěstidlo nebo kolej.'],
  ['heading', 'Změny'], ['item', 'Výhybky přímo u sebe se spojí, když se jejich ramena dotýkají.']],
  [['heading', 'Neu'], ['item', 'Gleise ohne Melder: Beim Bearbeiten hebt Hradlo jedes Gleis ohne Meldernummer hervor.'], ['item', 'Taste R: Sie dreht beim Bearbeiten die ausgewählte Weiche, das Signal oder das Gleis.'],
  ['heading', 'Änderungen'], ['item', 'Weichen direkt nebeneinander sind verbunden, wenn sich ihre Stränge berühren.']]];

async function make(lang) {
  const I = LANGUAGES.indexOf(lang), PORT = 8190 + I, URL_ = `http://127.0.0.1:${PORT}/`, say = (...t) => t[I];
  const HOME = `${ROOT}/target/promo/guide-${lang}`, OUT = `${ROOT}/docs/images/${lang}`;
  const inLanguage = (k, v) => typeof v === 'string' && v.split('|').length === 3 ? v.split('|')[I] : v;
  const wanted = (...names) => !only.length || names.some(n => only.includes(n));
  const browser = await chromium.launch({channel:'chrome', headless:true});
  let server, page;

  /// `change` changes the plan before the start
  async function open({height = H, sizes = '300-0-0-0', change = () => {}} = {}) {
    fs.rmSync(HOME, {recursive:true, force:true}); fs.mkdirSync(`${HOME}/plan.pictures`, {recursive:true});
    const plan = JSON.parse(JSON.stringify({...JSON.parse(asset('src/example.json')), ...MORE}), inLanguage);
    change(plan);
    fs.writeFileSync(`${HOME}/plan.json`, JSON.stringify(plan));
    for (const f of fs.readdirSync(TOOLS).filter(f => f.endsWith('.png'))) fs.copyFileSync(`${TOOLS}/${f}`, `${HOME}/plan.pictures/${f}`);
    server = spawn(`${ROOT}/target/debug/hradlo`, ['--simulator', '--no-window', '--language', lang, '--port', `${PORT}`, '--plan', `${HOME}/plan.json`], {env:{...process.env, HOME}, stdio:'ignore'});
    await wait(1200);
    page = await (await browser.newContext({viewport:{width:W, height}, deviceScaleFactor:SCALE, locale:lang})).newPage();
    page.on('pageerror', e => console.log(lang, 'page:', e.message));
    await page.context().addCookies(Object.entries({look:'jop', sizes, sounds:'off'}).map(([name, value]) => ({name, value, url:URL_})));
    await page.goto(URL_); await wait(3000);
    await page.evaluate(() => { if (guideOpen) openGuide(false); });
    await page.addStyleTag({content:'#simBar,#toast{display:none!important}*{caret-color:transparent!important}'});
  }
  async function close() {
    await page.context().close();
    const gone = new Promise(r => server.once('exit', r)); server.kill(); await gone;
  }
  /// The whole page, or only a rectangle around elements (selectors, or a piece of code) with an edge
  async function shot(name, around = null, edge = 0) {
    if (!wanted(name)) return;
    const clip = around && await page.evaluate(([around, edge]) => {
      const all = around.flatMap(a => a.startsWith('=') ? [eval(a.slice(1))].flat() : [...document.querySelectorAll(a)]).map(e => e.getBoundingClientRect()).filter(r => r.width);
      const [x, y] = [Math.max(0, Math.min(...all.map(r => r.left)) - edge), Math.max(0, Math.min(...all.map(r => r.top)) - edge)];
      return {x, y, width:Math.min(innerWidth, Math.max(...all.map(r => r.right)) + edge) - x, height:Math.min(innerHeight, Math.max(...all.map(r => r.bottom)) + edge) - y};
    }, [around, edge]);
    const file = `${HOME}/${name}.png`;
    await page.screenshot({path:file, ...(clip ? {clip} : {})});
    execFileSync('magick', [file, '-quality', '84', `${OUT}/${name}.webp`]);
    console.log(lang, name, execFileSync('magick', ['identify', '-format', '%wx%h', `${OUT}/${name}.webp`]).toString(), fs.statSync(`${OUT}/${name}.webp`).size);
  }
  const run = code => page.evaluate(code);
  const row = (a, what) => run(`trainRows.find(r => r.t && r.t.address === ${a}).${what}.click()`);
  const onPlan = (x, y) => page.evaluate(([x, y]) => { const q = new DOMPoint(x, y).matrixTransform(document.querySelector('#plan svg').getScreenCTM()); return [q.x, q.y]; }, [x, y]);
  const click = async (x, y) => { await page.mouse.click(...await onPlan(x, y)); await wait(250); };
  const away = () => page.mouse.move(2, 2);

  // --- the start screen, put together as in src/window.rs
  async function startScreen(name, change, f = async () => {}, around = null, edge = 0) {
    if (!wanted(name)) return;
    const system = (id, text, port) => ({id, name:text, port, speeds:[]});
    const start = {version:VERSION, update:{state:'newest'}, updates:true, lan:false, tablet:{address:'http://192.168.1.20:8050/', code:'482915', qr:null},
      systems:[system('loconet', say('LocoNet over the network (LbServer)', 'LocoNet po síti (LbServer)', 'LocoNet über das Netzwerk (LbServer)'), 5550), system('z21', 'Z21 (Roco, Fleischmann, DR5000, YaMoRC)', 21105)],
      system:'z21', address:'192.168.0.111', ports:[], problem:null,
      layouts:[{id:'home', name:say('Home layout', 'Domácí kolejiště', 'Heimanlage'), chosen:true}, {id:'example', name:say('Example', 'Ukázka', 'Beispiel'), chosen:false}], ...change};
    const html = asset('src/web/start.html').replace('<html lang="en">', `<html lang="${lang}">`).replace('/*start.css*/', () => asset('src/web/start.css')).replace('/*start.js*/', () => asset('src/web/start.js'))
      .replace('/*intro.js*/', '').replace('/*lang.js*/', () => asset('src/web/lang.js')).replace('<!--picture-->', () => asset('src/web/start.svg')).replace('<!--icon-->', () => asset('tools/icon.svg')).replace('/*start*/null', () => JSON.stringify(start));
    page = await (await browser.newContext({viewport:{width:1100, height:720}, deviceScaleFactor:SCALE, locale:lang})).newPage();
    page.on('pageerror', e => console.log(lang, name, e.message));
    await page.addInitScript(() => { window.ipc = {postMessage() {}}; });
    await page.route('**/*', r => r.fulfill({contentType:'text/html', body:html}));
    await page.goto('http://start.invalid/'); await wait(400); await f(); await wait(300);
    await shot(name, around, edge);
    await page.context().close();
  }

  await startScreen('start', {});
  await startScreen('update', {version:'0.2.21', update:{state:'new', version:'0.2.22', install:true, news:[{version:'0.2.22', lines:NEWS[I]}]}}, undefined, ['header', '#update'], 12);
  await startScreen('station', {}, () => run('editStation()'), ['=document.querySelector("#fields").parentElement.querySelector("h2")', '#fields', '#control'], 14);
  await startScreen('devices', {lan:true}, () => run(`document.querySelector('#settings').click(); document.activeElement.blur()`), ['#settingsDialog'], 0);
  await startScreen('profile', {}, () => run(`showForm('new'); document.activeElement.blur()`), ['#dialog'], 0);

  if (wanted('panel', 'locomotives', 'clock')) {
    await open();
    for (const a of [4, 5]) { await row(a, 'toggle'); await wait(900); }
    await row(3, 'drive'); await wait(600);
    await run(`cards[3].f[0].click()`); await wait(8000); await away();
    await shot('panel'); await shot('locomotives', ['.locos', '.throttles']);
    await run(`document.querySelector('#modelTime').click()`); await wait(500); await run(`document.activeElement.blur()`); await shot('clock', ['#dialog']);
    await close();
  }
  if (wanted('commands')) {
    await open({sizes:'300-0-480-0'}); await row(3, 'toggle'); await wait(5000);
    await run(`document.querySelector('#tab-traffic').click()`); await wait(500); await away(); await shot('commands', ['.side']); await close();
  }
  if (wanted('guide')) {
    await open(); await run(`openGuide(true); goTo('drive', 'control')`); await wait(800); await away(); await shot('guide'); await close();
  }
  if (wanted('route', 'signal')) {
    await open({sizes:'150-0-0-0'});
    await run(`signalViews.find(v => v.n.name === 'S-1E').g.dispatchEvent(new MouseEvent('click', {bubbles:true}))`); await wait(600);
    await shot('route', ['.workspace']); await close();
  }
  if (wanted('question')) {
    await open({sizes:'150-0-0-0'});
    // the train stands on the switches of the station throat
    await row(3, 'drive'); await wait(400);
    await run(`cards[3].s.value = 40; cards[3].s.dispatchEvent(new Event('input')); cards[3].s.dispatchEvent(new Event('change'))`);
    await page.waitForFunction(() => (state.sensors[5] || [])[0] === true, null, {timeout:20000}); await run(`cards[3].halt.click()`); await wait(1200);
    await run(`command('switch 3 0')`).catch(() => {}); await wait(700); await away(); await shot('question', ['.workspace']); await close();
  }
  if (wanted('sensors', 'lights', 'rules', 'rule', 'vehicle', 'wagon')) {
    await open({height:1000, change:p => p.locomotives.find(l => l.address === 5).helpers = [{address:14, reversed:true}]});
    for (const t of ['sensors', 'lights', 'rules']) { await run(`document.querySelector('#tab-${t}').click()`); await wait(500); await shot(t, [...(t === 'sensors' ? ['.locos'] : ['.locos .bar', '#list table'])]); }
    const dialog = async (name, code) => { await run(`${code}; document.activeElement.blur()`); await wait(700); await shot(name, ['#dialog']); await run(`document.querySelector('#dialog').close()`); };
    await dialog('rule', 'editRule(0)'); await dialog('vehicle', 'editLoco(5)'); await dialog('wagon', 'editWagon(60)');
    await close();
  }
  if (wanted('timetable')) {
    await open({sizes:'150-0-0-330'}); await run('openTimetable(3)'); await wait(3800); await away(); await shot('timetable', ['.workspace']); await close();
  }
  if (wanted('shunting')) {
    // the track next to it is free
    await open({sizes:'150-0-0-330', change:p => { for (const k of ['trains', 'locomotives']) p[k] = p[k].filter(x => [3, 5].includes(x.address)); }}); await run('openJourney(3)'); await wait(500);
    await run(`timetable.pick(plan.sections.findIndex(s => s.sensor === 2))`); await wait(2600); await away(); await shot('shunting', ['.workspace']); await close();
  }
  if (wanted('editor', 'turntable')) {
    await open({sizes:'150-0-0-300'}); await run(`document.querySelector('#edit').click()`); await wait(700);
    await run(`editor.setTool('select')`); await click(270, 400); await away(); await wait(400); await shot('editor', ['#tools', '.workspace']);
    await run(`editor.setTool('turntable')`); await click(300, 280);
    for (const line of [[[160, 280], [240, 280]], [[440, 280], [360, 280]], [[420, 240], [360, 260]]]) {
      await run(`editor.setTool('track')`); for (const p of line) await click(...p);
      await page.keyboard.press('Enter'); await wait(300);
    }
    await run(`editor.setTool('select')`); await click(300, 280);
    await run(`[...document.querySelectorAll('#properties button')].find(b => /^(Find the tracks|Najít koleje|Gleise)/.test(b.textContent)).click()`); await away(); await wait(400); await shot('turntable', ['.workspace']); await close();
  }
  if (wanted('board')) {
    const at = [365, 372, 380, 391, 368, 384]; let i = 0;
    await open({change:p => p.trains.forEach(t => t.stops.forEach(s => s.departs = at[i++]))}); await row(3, 'toggle'); await row(4, 'toggle'); await row(5, 'toggle'); await wait(1500);
    await page.setViewportSize({width:1000, height:520}); await page.goto(URL_ + 'board'); await wait(2500); await shot('board'); await close();
  }
  await browser.close();
}
await Promise.all((languages.length ? languages : LANGUAGES).map(l => make(l).catch(e => { console.log(l, 'FAILED', e.message.slice(0, 500)); process.exitCode = 1; })));
process.exit();

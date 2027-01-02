"use strict";
// Decoders: friendly settings, single CVs, address, backups. The program itself checks
// what stands on the programming track and reads every CV before and after writing.
// The key of a decoder is the address of a locomotive (11), or that of a module for
// switches or signals with a letter ("m200"), the same as in requests.
let decoders = {}, decodersVersion = -1, decoderDialog = null;
let openWhenKnown = null;      // key of a module that has just been added

const MAKERS = {13:say("home made", "podomácku vyrobený", "Eigenbau"), 33:"Silicon Railway", 58:"Kres", 62:"Tams", 78:"train-O-matic", 85:"Uhlenbrock", 95:"Sanda Kan",
  97:"Doehler & Haass", 99:"Lenz", 109:"Viessmann", 115:"Dietz", 117:"CT Elektronik", 123:"Massoth", 127:"Atlas", 129:"Digitrax",
  131:"Trix", 134:"LaisDcc", 141:"SoundTraxx", 143:"MRC", 145:"Zimo", 151:"ESU", 153:"TCS", 155:"Fleischmann", 157:"Kuehn",
  159:"LGB", 161:"Roco", 162:"Piko", 173:"Arnold"};
const share = v => `${(v / 2.55).toLocaleString(LOCALE, {maximumFractionDigits:v < 26 ? 1 : 0})} %`;
const seconds = v => say(`about ${(v * .9).toLocaleString(LOCALE, {maximumFractionDigits:0})} s`, `asi ${(v * .9).toLocaleString(LOCALE, {maximumFractionDigits:0})} s`, `etwa ${(v * .9).toLocaleString(LOCALE, {maximumFractionDigits:0})} s`);
const SETTINGS = [
  {cv:2, label:say("Start voltage", "Rozjezd", "Anfahrspannung"), title:say("Motor voltage at the lowest speed. Raise it when the locomotive does not start smoothly.", "Napětí motoru na nejnižší rychlost. Zvyšte ho, když se lokomotiva nerozjede plynule.", "Motorspannung bei der niedrigsten Geschwindigkeit. Erhöhen Sie sie, wenn die Lok nicht sanft anfährt."), show:share},
  {cv:3, label:say("Acceleration", "Zrychlení", "Anfahrverzögerung"), title:say("Time from standing to full speed", "Doba rozjezdu z klidu do plné rychlosti", "Zeit vom Stand bis zur vollen Geschwindigkeit"), show:v => v ? seconds(v) : say("at once", "hned", "sofort")},
  {cv:4, label:say("Braking", "Brzdění", "Bremsverzögerung"), title:say("Time from full speed to standing", "Doba brzdění z plné rychlosti do klidu", "Zeit von der vollen Geschwindigkeit bis zum Stand"), show:v => v ? seconds(v) : say("at once", "hned", "sofort")},
  {cv:5, label:say("Top speed", "Nejvyšší rychlost", "Höchstgeschwindigkeit"), title:say("Motor voltage at full speed", "Napětí motoru na plnou rychlost", "Motorspannung bei voller Geschwindigkeit"), show:v => v < 2 ? say("no limit", "bez omezení", "unbegrenzt") : share(v)},
  {cv:6, label:say("Middle speed", "Střední rychlost", "Mittlere Geschwindigkeit"), title:say("Motor voltage at the middle of the slider", "Napětí motoru v polovině jezdce", "Motorspannung in der Mitte des Reglers"), show:v => v < 2 ? say("by the decoder", "podle dekodéru", "nach dem Decoder") : share(v)}];
const ORDER = (a, b) => a.includes("=") - b.includes("=") || a.localeCompare(b, "en", {numeric:true});
const BITS = [[1, say("Runs the other way (swaps forward and backward)", "Jezdí obráceně (prohodí vpřed a vzad)", "Fährt andersherum (vertauscht vorwärts und rückwärts)")], [2, say("Fine speed control (28 and 128 steps)", "Jemné řízení rychlosti (28 a 128 stupňů)", "Feine Geschwindigkeitsregelung (28 und 128 Fahrstufen)")], [4, say("Runs on an analog layout too", "Jezdí i na analogovém kolejišti", "Fährt auch auf einer analogen Anlage")]];
/// Address, and what can not be written: never restored from a backup
const NOT_RESTORED = ["1", "7", "8", "17", "18", "19", "31", "32"];
/// ...of a module, and what locks it
const NOT_RESTORED_MODULE = ["1", "7", "8", "9", "15", "16"];
const BASIC = [1, 2, 3, 4, 5, 6, 7, 8, 17, 18, 29];
const BASIC_MODULE = [1, 7, 8, 9, 47, 48, 49, 50];
const LAST_MODULE = 2044;
const RESTART = say("Restart the module to apply the new settings: by the red button on the board, or by turning its power off and on.", "Aby nové nastavení platilo, modul restartujte: červeným tlačítkem na desce, nebo odpojte a připojte jeho napájení.", "Starten Sie das Modul neu, damit die neuen Einstellungen gelten: mit der roten Taste auf der Platine oder durch Aus- und Einschalten der Versorgung.");
/// Short name of a maker from the catalogue
const makerName = f => MAKERS[f.id] || f.m;
/// Home-made decoders are known by their family, not by the maker
const typeName = (family, model) => `${family.id === 13 ? family.f : makerName(family)}, ${model.n}`;
const isModule = owner => typeof owner === "string";
const addressOf = owner => isModule(owner) ? +owner.slice(1) : owner;
const modules = () => Object.keys(decoders).filter(o => o[0] === "m").sort((a, b) => decoderName(a).localeCompare(decoderName(b), LOCALE, {numeric:true}));
const byName = (all = plan.locomotives) => all.slice().sort((a, b) => a.name.localeCompare(b.name, LOCALE));
/// undefined = it is not in the list
function decoderName(owner) {
  return isModule(owner) ? decoders[owner] && (decoders[owner].name || say(`Module ${addressOf(owner)}`, `Modul ${addressOf(owner)}`, `Modul ${addressOf(owner)}`)) : vehicle(owner)?.name;
}
const plural = (n, one, few, many) => `${n} ${n === 1 ? one : n > 1 && n < 5 ? few : many}`;
const values = n => say(plural(n, "value", "values", "values"), plural(n, "hodnota", "hodnoty", "hodnot"), plural(n, "Wert", "Werte", "Werte"));
const day = t => new Date(t).toLocaleString(LOCALE, {day:"numeric", month:"numeric", hour:"numeric", minute:"2-digit"});

/// Sends a request; returns an error text or null
async function program(order) {
  try {
    const o = await fetch("/program", {method:"POST", headers:{"X-Hradlo-Panel":"1"}, body:JSON.stringify(order)});
    return o.ok ? null : (await o.text()).replace("CONFIRM: ", "");
  } catch { return say("the program does not respond", "program neodpovídá", "das Programm antwortet nicht"); }
}

class DecoderDialog {
  /// `owner` null = a module is going to be added
  constructor(owner, draft) {
    this.owner = owner; this.module = isModule(owner); this.main = false;
    this.draft = draft || {name:"", address:""};
    this.values = new Values(cv => this.known(cv));   // changes not written yet
    this.page = null;                                 // null = overview, otherwise the name of a page
    this.definition = null; this.choosing = null;     // choosing = models offered to the user
    this.single = {cv:"", value:""}; this.compared = null; this.taskId = state ? this.task()?.id : null;
    this.lastWrite = null;
    this.render();
    $("#decoder").showModal();
    loadCatalogue().then(() => this.loadDefinition()).catch(() => { this.missing = true; this.render(); });
  }
  close() { decoderDialog = null; $("#decoder").close(); }
  task() { return state.programming.task; }
  data() { return decoders[this.owner] || {cvs:{}, changes:[], backups:[]}; }
  /// Value read from the decoder, or at least the one from the newest backup
  known(cv) {
    const {cvs, backups} = this.data();
    return cvs[cv] ?? (backups.length ? backups[backups.length - 1].cvs[cv] : undefined);
  }
  async send(order) {
    const error = await program(order);
    if (error) toast(capital(error) + ".");
    return !error;
  }
  read(cvs) { return this.send({action:"read", address:this.owner, cvs}); }
  write(values, extra = {}) {
    this.lastWrite = values;
    return this.send({action:"write", address:this.owner, main:this.main, values, confirmed:true, ...extra});
  }
  /// Loads the definition of the chosen model
  async loadDefinition() {
    const model = this.data().model, key = model ? JSON.stringify(model) : "";
    if (!catalogue || this.definitionKey === key) return;
    this.definitionKey = key;
    const found = model && findModel(model);
    this.typeName = found ? typeName(found.family, found.model) : null;
    this.lost = !!model && !found;
    let definition = null;
    if (found) {
      try { definition = new Definition(await definitionPart(found.family.part), await definitionPart(1), found.model.n); }
      catch (e) { console.error(e); this.definitionKey = null; toast(say("The definition of the decoder could not be loaded.", "Popis dekodéru se nepodařilo načíst.", "Die Decoderdefinition konnte nicht geladen werden.")); }
    }
    if (decoderDialog !== this || this.definitionKey !== key) return;
    this.definition = definition;
    if (!definition?.pages.some(p => p.name === this.page)) this.page = null;
    this.render();
  }
  async chooseModel(family, model) {
    this.choosing = null;
    const chosen = family && {maker:family.m, family:family.f, model:model.n};
    if (await this.send({action:"model", address:this.owner, model:chosen})) toast(chosen ? say(`Type of the decoder: ${typeName(family, model)}.`, `Typ dekodéru: ${typeName(family, model)}.`, `Decodertyp: ${typeName(family, model)}.`) : say("The type of the decoder is cleared.", "Typ dekodéru je zrušený.", "Der Decodertyp ist gelöscht."));
    this.render();
  }
  /// The button asks once more before it does anything
  sure(label, question, action, attrs = {}) {
    return html("button", {type:"button", textContent:label, onclick:e => {
      const b = e.currentTarget;
      if (b.dataset.sure) { delete b.dataset.sure; b.textContent = label; return action(); }
      b.dataset.sure = 1; b.textContent = question;
      setTimeout(() => { if (b.dataset.sure) { delete b.dataset.sure; b.textContent = label; } }, 6000);
    }, ...attrs});
  }
  button(textContent, onclick, attrs = {}) { return html("button", {type:"button", textContent, onclick, ...attrs}); }
  render() {
    const o = $("#decoder"), f = o.querySelector("form"), scroll = o.scrollTop;
    const button = this.button;
    const place = (main, label) => html("label", {className:"inline"},
      html("input", {type:"radio", name:"place", checked:this.main === main, onchange:() => { this.main = main; this.render(); }}), label);
    f.onsubmit = e => e.preventDefault();
    this.progress = html("div", {className:"progress", role:"status"});
    this.shown = null;
    const page = this.definition?.pages.find(p => p.name === this.page);
    const tab = (name, label) => html("button", {type:"button", role:"tab", textContent:label, ariaSelected:String(this.page === name), onclick:() => { this.page = name; this.render(); o.scrollTop = 0; }});
    this.writeButton = this.sure(say("Write changes", "Zapsat změny", "Änderungen schreiben"), say("Really write?", "Opravdu zapsat?", "Wirklich schreiben?"), () => this.writeChanges(), {className:"primary ctl"});
    this.footer = html("div", {className:"footer"}, this.writeButton, button(say("Discard", "Zahodit", "Verwerfen"), () => { this.values.edits = {}; this.render(); }));
    f.replaceChildren(
      html("div", {className:"head"}, html("h3", {textContent:say("Programming of a decoder", "Programování dekodéru", "Programmierung eines Decoders")}),
        // the dialog covers the main button and trains may be running
        button(say("Stop all trains", "Stop všech vlaků", "Alle Züge anhalten"), () => command("stop"), {className:"ctl halt"}), button(say("Close", "Zavřít", "Schließen"), () => this.close())),
      this.chooseOwner(),
      ...(this.owner === null ? [] : this.module ? [html("p", {textContent:say(`Connect only ${decoderName(this.owner)} to the output for the programming track and turn on its own power supply too. The trains must stand.`, `Na výstup pro programovací kolej připojte jen ${decoderName(this.owner)} a zapojte mu i jeho vlastní napájení. Vlaky musí stát.`, `Schließen Sie an den Programmiergleisausgang nur ${decoderName(this.owner)} an und schalten Sie auch dessen eigene Versorgung ein. Die Züge müssen stehen.`)})]
        : [html("div", {className:"place"}, place(false, say("On the programming track", "Na programovací koleji", "Auf dem Programmiergleis")), place(true, say("On the main track", "Na trati", "Auf dem Hauptgleis"))),
          html("p", {textContent:this.main ? say("Writes even while running, but nothing can be read or checked.", "Zapisuje i za jízdy, ale nic se nedá přečíst ani zkontrolovat.", "Schreibt auch während der Fahrt, es lässt sich aber nichts lesen oder prüfen.")
            : say(`Only ${decoderName(this.owner)} may be on the programming track. The other trains must stand.`, `Na programovací koleji smí stát jen ${decoderName(this.owner)}. Ostatní vlaky musí stát.`, `Auf dem Programmiergleis darf nur ${decoderName(this.owner)} stehen. Die anderen Züge müssen stehen.`)})]),
      this.progress,
      ...(this.owner === null ? this.addView() : this.definition ? [html("div", {className:"parted"}, html("div", {className:"pages", role:"tablist"}, tab(null, say("Overview", "Přehled", "Übersicht")), ...this.definition.pages.map(p => tab(p.name, p.name))),
        html("div", {className:"part"}, ...(page ? this.pageView(page) : this.overview())))] : this.overview()), this.footer);
    o.scrollTop = scroll;
    this.showChanges(); this.update();
  }
  chooseOwner() {
    const option = key => html("option", {value:key, textContent:`${decoderName(key)} (${addressOf(key)})`, selected:key === this.owner});
    return html("select", {ariaLabel:say("What to program", "Co programovat", "Was programmiert wird"), autofocus:true, onchange:e => {
      const {value} = e.target, {main} = this;
      this.close(); openDecoder(value === "" ? null : value[0] === "m" ? value : +value);
      if (main && typeof decoderDialog.owner === "number") { decoderDialog.main = true; decoderDialog.render(); }
    }}, ...(plan.locomotives.length ? [html("optgroup", {label:say("Locomotives", "Lokomotivy", "Loks")}, ...byName().filter(l => isDcc(l.address)).map(l => option(l.address)))] : []),
      ...((plan.wagons || []).length ? [html("optgroup", {label:say("Wagons", "Vagony", "Wagen")}, ...byName(plan.wagons).map(w => option(w.address)))] : []),
      html("optgroup", {label:say("Modules for switches and signals", "Moduly výhybek a návěstidel", "Module für Weichen und Signale")}, ...modules().map(option), html("option", {value:"", textContent:say("Add a module…", "Přidat modul…", "Modul hinzufügen…"), selected:this.owner === null})));
  }
  importButton() {
    const files = html("input", {type:"file", accept:".xml", multiple:true, hidden:true, onchange:() => importJmri([...files.files])});
    return [this.button(say("Import from JMRI…", "Načíst z JMRI…", "Aus JMRI importieren…"), () => files.click(), {title:say("Choose files from the folder roster, all of them at once if you like", "Vyberte soubory ze složky roster, klidně všechny najednou", "Wählen Sie Dateien aus dem Ordner roster, auf Wunsch alle auf einmal")}), files];
  }
  /// A module that is not in the list yet
  addView() {
    const {draft} = this;
    const name = html("input", {type:"text", value:draft.name, maxLength:60, oninput:() => draft.name = name.value});
    const address = html("input", {type:"number", min:1, max:LAST_MODULE, value:draft.address, oninput:() => draft.address = address.value});
    return [
      html("p", {textContent:say("A module controls switches, signals or other accessories. The address is the first one it listens to. If you do not know it, connect the module and let it be read.", "Modul ovládá výhybky, návěstidla nebo jiné příslušenství. Adresa je ta první, na kterou slyší. Když ji neznáte, připojte modul a nechte ho přečíst.", "Ein Modul steuert Weichen, Signale oder anderes Zubehör. Die Adresse ist die erste, auf die es hört. Wenn Sie sie nicht kennen, schließen Sie das Modul an und lassen Sie sie auslesen.")}),
      html("div", {className:"value single"}, html("label", {className:"wide"}, say("Name", "Název", "Name"), name), html("label", {}, say("Address", "Adresa", "Adresse"), address)),
      html("div", {className:"buttons"}, this.button(say("Add", "Přidat", "Hinzufügen"), async () => {
        const a = +address.value, key = "m" + a;
        if (!name.value.trim()) return toast(say("Fill in the name of the module.", "Vyplňte název modulu.", "Geben Sie den Namen des Moduls ein."));
        if (!Number.isInteger(a) || a < 1 || a > LAST_MODULE) return toast(say(`The address must be 1 to ${LAST_MODULE}.`, `Adresa musí být 1 až ${LAST_MODULE}.`, `Die Adresse muss 1 bis ${LAST_MODULE} sein.`));
        if (decoders[key]) return toast(say(`${decoderName(key)} already has the address ${a}.`, `Adresu ${a} už má ${decoderName(key)}.`, `${decoderName(key)} hat bereits die Adresse ${a}.`));
        if (await this.send({action:"module", address:a, name:name.value})) openWhenKnown = key;
      }, {className:"primary"}), this.button(say("What is on the programming track?", "Co je na programovací koleji?", "Was ist auf dem Programmiergleis?"), () => this.send({action:"identify"}), {className:"ctl"})),
      html("h4", {textContent:say("Modules from JMRI", "Moduly z JMRI", "Module aus JMRI")}),
      html("p", {textContent:say("Choose their files from the folder roster. Their settings are added too.", "Vyberte jejich soubory ze složky roster. Přidají se i s nastavením.", "Wählen Sie ihre Dateien aus dem Ordner roster. Auch ihre Einstellungen werden übernommen.")}),
      html("div", {className:"buttons"}, ...this.importButton())];
  }
  async writeChanges() {
    const {values, left} = this.values.changes(this.main);
    if (!values.length) return toast(say("Read these values on the programming track first.", "Tyhle hodnoty nejdřív přečtěte na programovací koleji.", "Lesen Sie diese Werte zuerst auf dem Programmiergleis aus."));
    if (await this.write(values)) { this.values.edits = {}; if (left.length) toast(say(`Not written: CV ${left.join("; ")}. Read them on the programming track first.`, `Nezapsáno: CV ${left.join("; ")}. Nejdřív je přečtěte na programovací koleji.`, `Nicht geschrieben: CV ${left.join("; ")}. Lesen Sie sie zuerst auf dem Programmiergleis aus.`)); }
  }
  /// One page of the definition
  pageView(page) {
    const variables = this.definition.onPage(page), cvs = this.definition.cvs(variables).sort(ORDER);
    this.shown = new DefinitionPage(this.definition, this.values, page, {changed:() => this.showChanges(), read:cvs => this.read(cvs)});
    const unread = cvs.some(cv => this.known(cv) === undefined);
    return [
      ...(this.main || !cvs.length ? [] : [html("div", {className:"buttons"}, this.button(say("Read this page", "Přečíst tuhle kartu", "Diese Seite auslesen"), () => this.read(cvs), {className:"ctl" + (unread ? " primary" : ""), title:values(cvs.length)}))]),
      ...(unread && cvs.length ? [html("p", {textContent:this.main ? say("Grey values have not been read. They can be read only on the programming track.", "Šedé hodnoty nejsou přečtené. Číst jdou jen na programovací koleji.", "Graue Werte wurden nicht gelesen. Sie lassen sich nur auf dem Programmiergleis auslesen.") : say("Grey values have not been read. They can be changed only after reading.", "Šedé hodnoty nejsou přečtené. Měnit jdou až po přečtení.", "Graue Werte wurden nicht gelesen. Sie lassen sich erst nach dem Auslesen ändern.")})] : []),
      this.shown.element];
  }
  overview() {
    const {cvs, changes, backups} = this.data(), {button} = this;
    const number = (value, max, onchange, attrs = {}) => html("input", {type:"number", min:0, max, value:value ?? "", onchange, ...attrs});
    const empty = !Object.keys(cvs).length;
    const settings = SETTINGS.map(({cv, label, title, show}) => {
      const known = this.known(cv), value = this.values.byte(cv);
      const out = html("output", {textContent:value === undefined ? say("not read", "nepřečteno", "nicht gelesen") : show(value)});
      const slider = html("input", {type:"range", min:0, max:255, value:value ?? 0, disabled:value === undefined, ariaLabel:label});
      const exact = number(value, 255, null, {ariaLabel:`${label}, CV${cv}`, title:`CV${cv}`, disabled:value === undefined});
      const set = v => {
        v = Math.max(0, Math.min(255, Math.round(v) || 0));
        this.values.set(cv, v);
        slider.value = exact.value = v; out.textContent = show(v);
        row.classList.toggle("edited", v !== known); this.showChanges();
      };
      slider.oninput = () => set(+slider.value); exact.onchange = () => set(+exact.value);
      const row = html("div", {className:"setting" + (cv in this.values.edits ? " edited" : ""), title},
        html("div", {className:"between"}, label, out), html("div", {className:"value"}, slider, exact));
      return row;
    });
    const flags = this.values.byte(29);
    const bits = BITS.map(([bit, label]) => html("label", {className:"inline"},
      html("input", {type:"checkbox", disabled:flags === undefined || this.main, checked:!!(flags & bit), onchange:e => {
        this.values.set(29, e.target.checked ? bit : 0, bit); this.showChanges();
      }}), label));
    const {module} = this, address = number(addressOf(this.owner), module ? LAST_MODULE : 9983, null, {min:1, ariaLabel:say("New address", "Nová adresa", "Neue Adresse")});
    const any = html("input", {type:"checkbox"}), first = this.factoryAddress();
    const one = this.single, value = number(one.value, 255, e => one.value = e.target.value, {ariaLabel:say("Value", "Hodnota", "Wert")});
    const cv = html("input", {type:"text", value:one.cv, ariaLabel:say("CV number", "Číslo CV", "CV-Nummer"), title:say("For example 3, or with a page 31=16,32=0,257", "Třeba 3, nebo i se stránkou 31=16,32=0,257", "Zum Beispiel 3, oder mit Seite 31=16,32=0,257"), onchange:() => { one.cv = cv.value = cv.value.replace(/\s/g, ""); one.value = this.known(one.cv) ?? ""; value.value = one.value; }});
    const all = this.allCvs(), resets = this.definition?.data.resets || [[say("Return to the factory settings", "Vrátit do továrního nastavení", "Auf Werkseinstellungen zurücksetzen"), "8", 8]];
    return [
      ...(this.main ? [] : [html("div", {className:"buttons"},
        button(say("Read the settings", "Přečíst nastavení", "Einstellungen auslesen"), () => this.read(module ? BASIC_MODULE : BASIC), {className:"ctl" + (empty ? " primary" : "")}),
        button(say("What is on the track?", "Co je na koleji?", "Was ist auf dem Gleis?"), () => this.send({action:"identify"}), {className:"ctl"}))]),
      ...this.typeView(empty),

      ...(module ? this.moduleView() : [html("h4", {textContent:say("Driving", "Jízda", "Fahren")}), ...settings]),
      ...(!module && flags & 16 ? [html("p", {textContent:say("The decoder uses its own speed curve (CV67–94), so the start voltage, middle and top speed have no effect.", "Dekodér jezdí podle vlastní rychlostní křivky (CV67–94). Rozjezd, střední a nejvyšší rychlost se proto neuplatní.", "Der Decoder benutzt eine eigene Geschwindigkeitskennlinie (CV67–94), deshalb wirken Anfahrspannung, mittlere und Höchstgeschwindigkeit nicht.")})] : []),
      ...(module ? [] : bits), this.main ? html("p", {textContent:say("The tick boxes can be changed only on the programming track.", "Zaškrtávací volby jdou změnit jen na programovací koleji.", "Die Kontrollkästchen lassen sich nur auf dem Programmiergleis ändern.")}) : "",

      ...(this.main ? [] : [html("h4", {textContent:say("Address", "Adresa", "Adresse")}),
        html("p", {textContent:module ? say("It changes in the module and in this list. Switches and signals in the plan keep their addresses.", "Změní se v modulu i v tomhle seznamu. Výhybky a návěstidla v plánu mají dál svoje adresy.", "Geändert wird sie im Modul und in dieser Liste. Weichen und Signale im Gleisplan behalten ihre Adressen.") : say("It changes in the decoder, in the list of locomotives and in the timetable.", "Změní se v dekodéru i v seznamu lokomotiv a v jízdním řádu.", "Geändert wird sie im Decoder, in der Liste der Loks und im Fahrplan.")}),
        html("div", {className:"value"}, address, this.sure(say("Change the address", "Změnit adresu", "Adresse ändern"), say("Really change?", "Opravdu změnit?", "Wirklich ändern?"), () =>
          this.send({action:"address", address:this.owner, new:+address.value, any:any.checked, confirmed:true}), {className:"ctl"})),
        html("label", {className:"inline", title:say("Skips the check that this decoder is really on the track", "Vynechá kontrolu, že na koleji je opravdu tenhle dekodér", "Überspringt die Prüfung, ob wirklich dieser Decoder auf dem Gleis ist")}, any,
          `${module ? say("The module", "Modul", "Das Modul") : say("The decoder", "Dekodér", "Der Decoder")} ${say("has another address now", "má teď jinou adresu", "hat jetzt eine andere Adresse")}${first ? say(` (a new one has ${first}, for example)`, ` (třeba nový má ${first})`, ` (ein neues hat zum Beispiel ${first})`) : ""}`)]),

      html("h4", {textContent:say("Single CVs", "Jednotlivé CV", "Einzelne CVs")}),
      html("div", {className:"value single"}, html("label", {}, "CV", cv), html("label", {}, say("Value", "Hodnota", "Wert"), value),
        ...(this.main ? [] : [button(say("Read", "Přečíst", "Lesen"), async () => { if (!cv.value) return toast(say("Fill in the CV number.", "Vyplňte číslo CV.", "Geben Sie die CV-Nummer ein.")); if (await this.read([cv.value])) this.reading = cv.value; }, {className:"ctl"})]),
        this.sure(say("Write", "Zapsat", "Schreiben"), say("Really?", "Opravdu?", "Wirklich?"), () => {
          if (cv.value === "" || value.value === "") return toast(say("Fill in the CV number and the value.", "Vyplňte číslo CV i hodnotu.", "Geben Sie die CV-Nummer und den Wert ein."));
          this.write([{cv:cv.value, value:+value.value}]);
        }, {className:"ctl"})),

      ...(this.main ? [] : [html("h4", {textContent:say("Factory settings", "Tovární nastavení", "Werkseinstellungen")}),
        html("p", {textContent:`${say("Erases all settings, usually even the address", "Smaže všechna nastavení, většinou i adresu", "Löscht alle Einstellungen, meist auch die Adresse")}${first ? say(` (it will be ${first})`, ` (bude mít ${first})`, ` (sie wird ${first} sein)`) : ""}. ${say("Save a backup first.", "Nejdřív uložte zálohu.", "Legen Sie zuerst eine Sicherung an.")}${
          resets.some(([label]) => /^(Number of addresses|Počet adres)/.test(label)) ? say(" The number on the button says how many addresses each signal will have.", " Číslo u tlačítka říká, kolik adres pak bude mít každé návěstidlo.", " Die Zahl auf der Schaltfläche gibt an, wie viele Adressen jedes Signal haben wird.") : ""}`}),
        html("div", {className:"buttons"}, ...resets.map(([label, cv, value]) => this.sure(label || `CV${cv} = ${value}`, say("Really erase the settings?", "Opravdu smazat nastavení?", "Einstellungen wirklich löschen?"), () =>
          this.send({action:"reset", address:this.owner, cv, value, confirmed:true}), {className:"ctl", title:say(`Writes ${value} to CV${cv}`, `Zapíše ${value} do CV${cv}`, `Schreibt ${value} in CV${cv}`)})))]),

      html("h4", {textContent:say("Backups", "Zálohy", "Sicherungen")}),
      html("div", {className:"buttons"},
        ...(this.main ? [] : [button(module ? say("Read the whole module", "Přečíst celý modul", "Ganzes Modul auslesen") : say("Read the whole decoder", "Přečíst celý dekodér", "Ganzen Decoder auslesen"), () => this.read(all), {className:"ctl", title:`${values(all.length)}, ${say("it may take", "může trvat i", "das kann dauern:")} ${all.length > 400 ? say("half an hour", "půl hodiny", "eine halbe Stunde") : say("several minutes", "několik minut", "einige Minuten")}`})]),
        button(say("Save a backup", "Uložit zálohu", "Sicherung anlegen"), () => this.send({action:"backup", address:this.owner, name:say(`Backup ${day(Date.now())}`, `Záloha ${day(Date.now())}`, `Sicherung ${day(Date.now())}`)}), {disabled:empty, title:say("Saves everything that has been read from the decoder", "Uloží všechno, co je z dekodéru přečtené", "Speichert alles, was aus dem Decoder gelesen wurde")}),
        ...this.importButton()),
      ...backups.slice().reverse().map(b => this.backupView(b, cvs)),
      ...(changes.length ? [html("h4", {textContent:say("Last changes", "Poslední změny", "Letzte Änderungen")}), html("ul", {className:"changes"}, ...changes.slice(-10).reverse().map(c =>
        html("li", {}, html("time", {textContent:day(c.time)}), `CV${c.cv}: ${c.old ?? "?"} → ${c.new}${c.verified ? "" : say(" (not verified)", " (neověřeno)", " (nicht geprüft)")}`,
          ...(c.old === null ? [] : [button(say("Undo…", "Vrátit…", "Rückgängig…"), () => { this.single = {cv:String(c.cv), value:c.old}; this.render(); $("#decoder .single").scrollIntoView({block:"center"}); }, {title:say("Prepares the original value for writing", "Připraví původní hodnotu k zápisu", "Bereitet den ursprünglichen Wert zum Schreiben vor")})]))))] : [])];
  }
  /// The address of a new decoder, as far as it is known
  factoryAddress() { return this.module ? this.definition?.variables.find(v => v.c?.join() === "1,9")?.d : 3; }
  moduleView() {
    const name = html("input", {type:"text", value:decoderName(this.owner), maxLength:60, ariaLabel:say("Name of the module", "Název modulu", "Name des Moduls")}), address = addressOf(this.owner);
    return [html("h4", {textContent:say("Name", "Název", "Name")}), html("div", {className:"value"}, name,
      this.button(say("Rename", "Přejmenovat", "Umbenennen"), async () => { if (await this.send({action:"module", address, name:name.value})) toast(say("The name is saved.", "Název je uložený.", "Der Name ist gespeichert.")); }),
      this.sure(say("Remove from the list", "Odebrat ze seznamu", "Aus der Liste entfernen"), say("Really, with the backups too?", "Opravdu i se zálohami?", "Wirklich, auch mit den Sicherungen?"), () => this.send({action:"remove", address})))];
  }
  /// Which decoder it is, and the choice of its type
  typeView(empty) {
    const maker = this.known(8), version = this.known(7), {model} = this.data(), {button} = this;
    const about = maker === undefined ? say("The values have not been read. Read the decoder, or import files from JMRI below.", "Hodnoty nejsou přečtené. Přečtěte dekodér, nebo dole načtěte soubory z JMRI.", "Die Werte wurden nicht gelesen. Lesen Sie den Decoder aus oder importieren Sie unten Dateien aus JMRI.")
      : this.module ? `${say("Version of the program in the module", "Verze programu v modulu", "Programmversion im Modul")}: ${version ?? say("not read", "nepřečtená", "nicht gelesen")}.${empty ? say(" The values come from a backup, the module has not been read.", " Hodnoty jsou ze zálohy, modul není přečtený.", " Die Werte stammen aus einer Sicherung, das Modul wurde nicht ausgelesen.") : ""}`
      : `${say("Manufacturer", "Výrobce", "Hersteller")} ${MAKERS[maker] || say(`no. ${maker}`, `č. ${maker}`, `Nr. ${maker}`)}${version === undefined ? "" : `, ${say("version", "verze", "Version")} ${version}`}.${empty ? say(" The values come from a backup, the decoder has not been read.", " Hodnoty jsou ze zálohy, dekodér není přečtený.", " Die Werte stammen aus einer Sicherung, der Decoder wurde nicht ausgelesen.") : ""}`;
    if (this.missing) return [html("p", {textContent:about}), html("p", {textContent:say("The definitions of decoders are missing, so only what all decoders have in common can be changed.", "Popisy dekodérů u aplikace chybí, proto jde měnit jen to, co mají všechny dekodéry společné.", "Die Decoderdefinitionen fehlen, deshalb lässt sich nur ändern, was alle Decoder gemeinsam haben.")})];
    const parts = [html("p", {textContent:about}),
      html("div", {className:"between type"}, html("span", {}, say("Type of the decoder: ", "Typ dekodéru: ", "Decodertyp: "), html("b", {textContent:model ? this.typeName || `${model.maker}, ${model.model}` : say("not chosen", "nevybraný", "nicht gewählt")})),
        html("span", {className:"buttons"},
          ...(this.main ? [] : [button(say("Recognize", "Poznat", "Erkennen"), () => { this.recognising = true; this.send({action:"identify", address:this.owner}); }, {className:"ctl", title:say("Asks the decoder on the programming track", "Zeptá se dekodéru na programovací koleji", "Fragt den Decoder auf dem Programmiergleis ab")})]),
          button(this.choosing ? say("Hide the choice", "Skrýt výběr", "Auswahl ausblenden") : model ? say("Change", "Změnit", "Ändern") : say("Choose", "Vybrat", "Wählen"), () => { this.choosing = this.choosing ? null : {maker, name:this.lost ? undefined : model?.maker}; this.render(); })))];
    if (this.lost) parts.push(html("p", {className:"error", textContent:say("This type is not among the definitions, choose another one.", "Tenhle typ v popisech dekodérů není, vyberte jiný.", "Dieser Typ ist nicht in den Definitionen, wählen Sie einen anderen.")}));
    if (!model && !this.choosing) parts.push(html("p", {textContent:this.module ? say("The type shows all its settings, such as outputs or signals.", "Podle typu se ukážou všechna jeho nastavení, třeba výstupy nebo návěstidla.", "Der Typ zeigt alle Einstellungen, zum Beispiel Ausgänge oder Signale.") : say("The type shows all its settings: lights, functions, sounds and others.", "Podle typu se ukážou všechna jeho nastavení: světla, funkce, zvuky a další.", "Der Typ zeigt alle Einstellungen: Beleuchtung, Funktionen, Geräusche und weitere.")}));
    if (this.choosing && catalogue) parts.push(this.chooser());
    if (this.definition?.data.nodirect) parts.push(html("p", {textContent:say("This decoder has no direct programming, reading and writing may not work.", "Tenhle dekodér neumí přímé programování, čtení a zápis nemusí fungovat.", "Dieser Decoder kennt keine direkte Programmierung, Lesen und Schreiben funktionieren vielleicht nicht.")}));
    return parts;
  }
  chooser() {
    const {choosing} = this, all = catalogue.flatMap(family => family.models.filter(m => !m.hidden).map(model => ({family, model})));
    // both kinds are offered only by the search, some definitions do not say which one it is
    const ours = f => !!f.module === this.module, last = this.module && !choosing.name && !catalogue.some(f => ours(f) && f.id === choosing.maker) ? 13 : choosing.maker;
    const offered = choosing.models || all.filter(({family}) => ours(family) && (family.m === choosing.name || !choosing.name && family.id === last));
    const makers = [...new Set(catalogue.filter(f => ours(f) && f.models.some(m => !m.hidden)).map(f => f.m))].map(m => [m, makerName(catalogue.find(f => f.m === m))]).sort(([, a], [, b]) => a.localeCompare(b, LOCALE));
    const chosen = choosing.name ?? offered[0]?.family.m ?? "";
    const list = html("select", {size:9, ariaLabel:say("Model", "Model", "Modell"), ondblclick:() => use.click()});
    const fill = () => {
      const words = find.value.toLowerCase().split(" ").filter(Boolean), pool = words.length && !choosing.models ? all : offered, groups = new Map();
      const fits = pool.map((x, i) => [x, i]).filter(([{family, model}]) => words.every(w => `${makerName(family)} ${family.m} ${family.f} ${model.n}`.toLowerCase().includes(w)));
      for (const [x, i] of fits.slice(0, 400)) { if (!groups.has(x.family)) groups.set(x.family, []); groups.get(x.family).push(html("option", {value:i, textContent:x.model.n})); }
      list.pool = pool; list.replaceChildren(...[...groups].map(([f, options]) => html("optgroup", {label:words.length && !choosing.models ? `${makerName(f)}: ${f.f}` : f.f}, ...options)));
    };
    const find = html("input", {type:"search", placeholder:say("Search all types", "Hledat ve všech typech", "Alle Typen durchsuchen"), ariaLabel:say("Search for a type of decoder", "Hledat typ dekodéru", "Decodertyp suchen"), oninput:fill});
    const use = this.button(say("Use", "Použít", "Übernehmen"), () => { const x = list.pool[list.value]; if (list.value === "") return toast(say("First choose a type from the list.", "Nejdřív vyberte typ ze seznamu.", "Wählen Sie zuerst einen Typ aus der Liste.")); this.chooseModel(x.family, x.model); }, {className:"primary"});
    fill();
    return html("div", {className:"backup chooser"},
      ...(choosing.models ? [html("p", {textContent:say("By its answers the decoder can be one of these. Choose the one written on the package or on the decoder.", "Podle odpovědí dekodéru to může být jeden z těchhle. Vyberte ten, který je na obalu nebo na dekodéru.", "Nach seinen Antworten kann der Decoder einer von diesen sein. Wählen Sie den, der auf der Verpackung oder auf dem Decoder steht.")})]
        : [html("select", {ariaLabel:say("Manufacturer", "Výrobce", "Hersteller"), onchange:e => { this.choosing = {name:e.target.value}; this.render(); }}, html("option", {value:"", textContent:say("Manufacturer", "Výrobce", "Hersteller")}), ...makers.map(([value, textContent]) => html("option", {value, textContent, selected:value === chosen}))), find]),
      list, html("div", {className:"buttons"}, use, ...(choosing.models ? [this.button(say("Choose from all", "Vybrat ze všech", "Aus allen wählen"), () => { this.choosing = {maker:this.known(8)}; this.render(); })] : []),
        ...(this.data().model ? [this.button(say("No type", "Bez typu", "Kein Typ"), () => this.chooseModel(null))] : [])));
  }
  /// Everything the decoder is known to have, or the usual range
  allCvs() {
    if (this.definition) return [...new Set([...(this.module ? BASIC_MODULE : BASIC).map(String), ...this.definition.allCvs()])].sort(ORDER);
    const known = [this.data().cvs, ...this.data().backups.map(b => b.cvs)].flatMap(c => Object.keys(c).map(Number));
    return [...new Set([...Array.from({length:68}, (_, i) => i + 1), ...known.filter(n => n <= 256)])].sort((a, b) => a - b);
  }
  /// The address stays, and so does what the decoder only tells about itself
  restorable(cv) {
    if ((this.module ? NOT_RESTORED_MODULE : NOT_RESTORED).includes(cv)) return false;
    if (!this.definition) return +cv <= 256;
    this.writable ||= {of:null};
    if (this.writable.of !== this.definition) {
      const all = [...this.definition.variables, ...(this.definition.esu || []).flatMap(r => r.blocks.flatMap(b => b.items))];
      this.writable = {of:this.definition, cvs:new Set(all.filter(v => !v.ro && !v.wo && v.c).flatMap(v => v.c))};
    }
    return this.writable.cvs.has(cv);
  }
  backupView(b, cvs) {
    const differs = Object.entries(b.cvs).filter(([cv, v]) => this.restorable(cv) && cvs[cv] !== v).sort(([a], [b]) => ORDER(a, b));
    const compared = this.compared === b.name, LIMIT = 60;
    const known = differs.filter(([cv]) => cvs[cv] !== undefined);
    return html("div", {className:"backup"},
      html("div", {className:"between"}, html("b", {textContent:b.name}), html("span", {textContent:`${Object.keys(b.cvs).length} CV`})),
      html("div", {className:"buttons"},
        html("button", {type:"button", textContent:compared ? say("Hide the differences", "Skrýt rozdíly", "Unterschiede ausblenden") : say("Compare", "Porovnat", "Vergleichen"), onclick:() => { this.compared = compared ? null : b.name; this.render(); }}),
        ...(this.main || !differs.length ? [] : [this.sure(say("Restore", "Obnovit", "Wiederherstellen"), say(`Write up to ${differs.length} CVs?`, `Zapsat až ${differs.length} CV?`, `Bis zu ${differs.length} CVs schreiben?`), () =>
          this.write(differs.map(([cv, value]) => cv === "29" && !this.module ? {cv, value, mask:0xDF} : {cv, value})), {className:"ctl", title:say("The address does not change", "Adresa se nemění", "Die Adresse ändert sich nicht")})]),
        this.sure(say("Delete", "Smazat", "Löschen"), say("Really delete?", "Opravdu smazat?", "Wirklich löschen?"), () => this.send({action:"forget", address:this.owner, name:b.name}))),
      ...(compared ? [html("p", {textContent:known.length ? known.slice(0, LIMIT).map(([cv, v]) => say(`CV${cv}: now ${cvs[cv]}, ${v} in the backup`, `CV${cv}: teď ${cvs[cv]}, v záloze ${v}`, `CV${cv}: jetzt ${cvs[cv]}, in der Sicherung ${v}`)).join("; ") + (known.length > LIMIT ? say(` and ${known.length - LIMIT} more.`, ` a dalších ${known.length - LIMIT}.`, ` und ${known.length - LIMIT} weitere.`) : ".")
        : Object.keys(cvs).length ? say("What has been read from the decoder agrees with the backup.", "Co je z dekodéru přečtené, souhlasí se zálohou.", "Was aus dem Decoder gelesen wurde, stimmt mit der Sicherung überein.") : say("The decoder has not been read, there is nothing to compare.", "Dekodér není přečtený, není s čím porovnat.", "Der Decoder wurde nicht ausgelesen, es gibt nichts zu vergleichen.")})] : []));
  }
  showChanges() {
    const n = this.values.count();
    delete this.writeButton.dataset.sure;
    this.writeButton.textContent = say("Write changes", "Zapsat změny", "Änderungen schreiben");
    this.writeButton.title = Object.keys(this.values.edits).sort(ORDER).slice(0, 20).map(cv => `CV${cv}`).join("; ");
    this.footer.hidden = !n;
  }
  /// Called with every new state of the program
  update() {
    const t = this.task(), running = !!t && t.running;
    if (t && t.id !== this.taskId && !running) {
      this.taskId = t.id;
      this.showResult(t);
    }
    $("#decoder").querySelectorAll(".ctl:not(.halt)").forEach(b => b.disabled = running || !state.connected);
    if (running) this.showProgress(t);
  }
  showProgress(t) {
    const what = ["write", "address", "reset"].includes(t.kind) ? say("Writing", "Zapisuji", "Schreiben") : say("Reading", "Čtu", "Lesen");
    if (!this.bar || !this.bar.isConnected) {
      this.bar = html("progress", {}); this.barText = html("span");
      this.progress.replaceChildren(this.barText, this.bar, html("button", {type:"button", textContent:say("Stop", "Zastavit", "Anhalten"), onclick:() => program({action:"cancel"})}));
    }
    this.bar.max = t.total; this.bar.value = t.done;
    text(this.barText, `${what}${t.cv ? ` CV${t.cv}` : ""} (${t.done}/${t.total})`);
  }
  showResult(t) {
    const {address, module, maker, version, product} = t.found, found = address === null ? null : module ? "m" + address : address, name = found !== null && decoderName(found), parts = [];
    const recognising = this.recognising && t.kind === "identify"; this.recognising = false;
    if (t.error) parts.push(html("p", {className:"error", textContent:capital(t.error) + "."}));
    else if (t.kind === "identify") parts.push(html("p", {textContent:`${say("On the track:", "Na koleji je", "Auf dem Gleis:")} ${name ? `${name}, ` : `${module ? say("a module", "modul", "ein Modul") : say("a decoder", "dekodér", "ein Decoder")}${say(" that is not in the list: ", ", který v seznamu není: ", ", nicht in der Liste: ")}`}${say("address", "adresa", "Adresse")} ${address ?? say("unknown", "neznámá", "unbekannt")}`
      + `${maker === null || module ? "" : `, ${say("manufacturer", "výrobce", "Hersteller")} ${MAKERS[maker] || say(`no. ${maker}`, `č. ${maker}`, `Nr. ${maker}`)}`}${version === null ? "" : `, ${say("version", "verze", "Version")} ${version}`}${product === null ? "" : `, ${say("product number", "číslo výrobku", "Produktnummer")} ${product}`}.`}));
    else if (t.kind === "read") parts.push(html("p", {textContent:say(`${t.total - t.missing.length} of ${t.total} CVs read.`, `Přečteno ${t.total - t.missing.length} z ${t.total} CV.`, `${t.total - t.missing.length} von ${t.total} CVs gelesen.`) + (t.missing.length && t.missing.length < 20 ? ` ${say("The decoder does not have CV", "Dekodér nemá CV", "Der Decoder hat diese CV nicht:")} ${t.missing.join("; ")}.` : "")}));
    else if (t.kind === "reset") parts.push(html("p", {textContent:`${this.module ? say("The module", "Modul", "Das Modul") : say("The decoder", "Dekodér", "Der Decoder")} ${say("has the factory settings and its address is now probably", "je v továrním nastavení a adresu má teď nejspíš", "hat die Werkseinstellungen, die Adresse ist jetzt wahrscheinlich")} ${this.factoryAddress() ?? say("different", "jinou", "anders")}. ${
      say("Give the old one back below, in the part Address, and tick there that it has another one now.", "Vrátíte mu ji níž v části Adresa, zaškrtněte tam, že má teď jinou.", "Die alte Adresse stellen Sie unten im Teil Adresse wieder her, haken Sie dort an, dass jetzt eine andere gilt.")}`}));
    else parts.push(html("p", {textContent:t.written ? `${say(`${t.written} CVs written`, `Zapsáno ${t.written} CV`, `${t.written} CVs geschrieben`)}${t.main ? "" : say(" and checked", " a zkontrolováno", " und geprüft")}.${this.module ? ` ${RESTART}` : ""}` : say("The decoder already had these values.", "Dekodér už tyhle hodnoty měl.", "Der Decoder hatte diese Werte bereits.")}));
    if (name && found !== this.owner) parts.push(html("button", {type:"button", textContent:say(`Go to: ${name}`, `Přejít na: ${name}`, `Öffnen: ${name}`), onclick:() => { this.close(); openDecoder(found); }}));
    else if (module && !name && t.kind === "identify") parts.push(html("button", {type:"button", className:"primary", textContent:say("Add to the list…", "Přidat do seznamu…", "Zur Liste hinzufügen…"), onclick:() => { this.close(); openDecoder(null, {name:"", address}); }}));
    else if (!t.error && t.kind === "identify" && catalogue && maker !== null && module === this.module && (recognising || found === this.owner)) parts.push(...this.recognised(suitableModels(maker, version, product, module), recognising));
    if (t.silent && this.module) parts.push(html("p", {textContent:say("Check that the module has its own power too. It can also be locked, then it can not be read or changed.", "Zkontrolujte, že má modul i svoje napájení. Taky může být zamčený, potom se nedá číst ani měnit.", "Prüfen Sie, ob das Modul auch eine eigene Versorgung hat. Es kann auch gesperrt sein, dann lässt es sich nicht lesen oder ändern.")}),
      this.sure(say("Unlock", "Odemknout", "Entsperren"), say("Really, even though I do not know what is connected?", "Opravdu, i když nevím, co je připojené?", "Wirklich, obwohl nicht bekannt ist, was angeschlossen ist?"), () => this.write([{cv:15, value:255}], {unchecked:true}), {title:say("Writes the universal key 255 to CV15", "Zapíše do CV15 univerzální klíč 255", "Schreibt den Universalschlüssel 255 in CV15")}));
    // the decoder can not be read at all: the user may still decide to write
    const plain = this.lastWrite && this.lastWrite.every(v => v.mask === undefined);
    if (t.error && t.kind === "write" && !t.main && !this.module && found === null && !t.written && plain) parts.push(this.sure(say("Write without a check", "Zapsat bez kontroly", "Ohne Prüfung schreiben"), say("Really, even though I do not know what is on the track?", "Opravdu, i když nevím, co na koleji stojí?", "Wirklich, obwohl nicht bekannt ist, was auf dem Gleis ist?"), () => this.write(this.lastWrite, {unchecked:true})));
    this.progress.replaceChildren(...parts);
    this.bar = null;
  }
  recognised(models, asked) {
    if (!models.length) return asked ? [html("p", {textContent:say("The definitions do not tell the type, choose it by hand.", "Podle popisů se typ poznat nedá, vyberte ho ručně.", "Aus den Definitionen ergibt sich der Typ nicht, wählen Sie ihn von Hand.")})] : [];
    const [{family, model}] = models, now = this.data().model;
    if (models.some(x => now && sameModel(x.family, x.model, now))) return [html("p", {textContent:say(`It fits the chosen type ${now.model}.`, `Odpovídá vybranému typu ${now.model}.`, `Passt zum gewählten Typ ${now.model}.`)})];
    if (models.length === 1) return [html("p", {textContent:say(`By its answers it is ${typeName(family, model)}.`, `Podle odpovědí je to ${typeName(family, model)}.`, `Nach den Antworten ist es ${typeName(family, model)}.`)}), this.button(say("Use this type", "Použít tenhle typ", "Diesen Typ übernehmen"), () => this.chooseModel(family, model), {className:"primary"})];
    return [html("p", {textContent:say(`${plural(models.length, "type fits", "types fit", "types fit")}.`, `Odpovídá mu ${plural(models.length, "typ", "typy", "typů")}.`, `${plural(models.length, "Typ passt", "Typen passen", "Typen passen")}.`)}), this.button(say("Choose a type…", "Vybrat typ…", "Typ wählen…"), () => { this.choosing = {models}; this.page = null; this.keep(() => this.render()); })];
  }
  /// Renders again without losing the last result
  keep(render) {
    const shown = [...this.progress.childNodes];
    render();
    if (!this.task()?.running) this.progress.replaceChildren(...shown);
  }
  /// The stored values have changed
  stored() {
    if (this.reading) { this.single = {cv:this.reading, value:this.data().cvs[this.reading] ?? ""}; this.reading = null; }
    // what has been written is no longer an edit
    for (const [cv, {value, mask}] of Object.entries(this.values.edits)) this.values.set(cv, value, mask);
    this.keep(() => this.render());
    this.loadDefinition();
  }
}
/// `owner` null = add a module, `draft` = what is already known about it
function openDecoder(owner, draft) {
  if (decoderDialog) decoderDialog.close();
  decoderDialog = new DecoderDialog(owner === undefined ? byName()[0]?.address ?? modules()[0] ?? null : owner, draft);
}
/// The address of the shown decoder may have just been changed, or it is no longer in the list
function followDecoder() {
  if (decoderName(decoderDialog.owner) !== undefined) return;
  const t = state.programming.task, {module} = decoderDialog;
  const now = t && t.kind === "address" && t.found.address !== null && t.found.module === module ? module ? "m" + t.found.address : t.found.address : null;
  decoderDialog.close();
  if (now !== null && decoderName(now) !== undefined) { openDecoder(now); decoderDialog.taskId = null; }
  else if (module) openDecoder();
}
/// In the form of a new vehicle: the decoder on the programming track tells its address
let reading = null;                                  // waits for the answer
function decoderReader(address) {
  const out = html("p", {role:"status"}), open = (textContent, onclick) => html("button", {type:"button", textContent, onclick:() => { $("#dialog").close(); onclick(); }});
  const show = t => {
    const {module, maker, version} = t.found, found = t.found.address, owner = module ? "m" + found : found;
    out.className = t.error ? "error" : "";
    if (t.error) return out.replaceChildren(capital(t.error) + ".");
    if (module) return out.replaceChildren(say(`A module with the address ${found} is on the track. `, `Na koleji je modul s adresou ${found}. `, `Auf dem Gleis ist ein Modul mit der Adresse ${found}. `),
      decoderName(owner) ? open(say("Programming…", "Programování…", "Programmierung…"), () => openDecoder(owner)) : open(say("Add the module…", "Přidat modul…", "Modul hinzufügen…"), () => openDecoder(null, {name:"", address:found})));
    if (vehicle(found)) return out.replaceChildren(say(`${decoderName(found)} already has the address ${found}. `, `Adresu ${found} už má ${decoderName(found)}. `, `${decoderName(found)} hat bereits die Adresse ${found}. `),
      open(say("Edit", "Upravit", "Bearbeiten"), () => wagonOf(found) ? editWagon(found) : editLoco(found)));
    address.value = found;
    out.textContent = [say(`Address ${found}`, `Adresa ${found}`, `Adresse ${found}`), maker !== null && `${say("manufacturer", "výrobce", "Hersteller")} ${MAKERS[maker] || say(`no. ${maker}`, `č. ${maker}`, `Nr. ${maker}`)}`, version !== null && `${say("version", "verze", "Version")} ${version}`].filter(Boolean).join(", ") + ".";
  };
  const button = html("button", {type:"button", className:"ctl", textContent:say("Read the decoder", "Přečíst dekodér", "Decoder auslesen"), onclick:async () => {
    if (reading) return;
    const last = state.programming.task?.id;
    out.className = ""; out.textContent = say("Reading…", "Čtu…", "Wird gelesen…");
    reading = () => {
      const t = state.programming.task;
      if (!out.isConnected) reading = null;
      else if (t && t.id !== last && !t.running) { reading = null; show(t); }
    };
    const error = await program({action:"identify"});
    if (error) { reading = null; out.className = "error"; out.textContent = capital(error) + "."; }
  }});
  return html("div", {className:"reader"}, button, html("span", {className:"quiet", textContent:say("Only this vehicle may be on the programming track.", "Na programovací koleji smí být jen toto vozidlo.", "Auf dem Programmiergleis darf nur dieses Fahrzeug stehen.")}), out);
}
/// In the form of a new locomotive: the list of the Central Station fills in the name and the address
let listing = null;                                  // waits for the list
function stationReader(fill) {
  const out = html("div", {role:"status"});
  const show = () => {
    const all = state.listed.all || [], free = all.filter(([a]) => !vehicle(a));
    if (!state.listed.all) return out.replaceChildren(html("p", {className:"error", textContent:say("The command station has not sent its list.", "Centrála svůj seznam neposlala.", "Die Zentrale hat ihre Liste nicht gesendet.")}));
    if (!free.length) return out.replaceChildren(html("p", {textContent:all.length ? say("All its locomotives are in the list already.", "Všechny její lokomotivy už v seznamu jsou.", "Alle ihre Loks sind bereits in der Liste.") : say("The command station has no locomotives.", "Centrála nemá žádné lokomotivy.", "Die Zentrale hat keine Loks.")}));
    const choice = html("select", {ariaLabel:say("Locomotive of the command station", "Lokomotiva z centrály", "Lok aus der Zentrale"), onchange:() => choice.selectedIndex && fill(...free[choice.selectedIndex - 1])},
      html("option", {textContent:say("Choose a locomotive…", "Vyberte lokomotivu…", "Lok wählen…")}), ...free.map(([a, name]) => html("option", {textContent:`${name} (${shownAddress(a)})`})));
    out.replaceChildren(choice);
  };
  const button = html("button", {type:"button", className:"ctl", textContent:say("Read from the command station", "Načíst z centrály", "Aus der Zentrale lesen"), onclick:async () => {
    if (listing) return;
    const last = state.listed.ends;
    out.replaceChildren(html("p", {textContent:say("Reading…", "Čtu…", "Wird gelesen…")}));
    if (!await command("ask-locomotives")) return out.replaceChildren();
    listing = () => {
      if (!out.isConnected) listing = null;
      else if (state.listed.ends !== last) { listing = null; show(); }
    };
  }});
  return html("div", {className:"reader"}, button, out);
}
/// The tab with modules; their settings are changed only in the window for programming
LISTS.modules = {
  empty:say("There are no modules. \"Add\" makes one, such as a module that controls switches or signals.", "Žádné moduly tu nejsou. „Přidat“ založí třeba modul, který ovládá výhybky nebo návěstidla.", "Es gibt keine Module. „Hinzufügen“ legt eines an, etwa für Weichen oder Signale."),
  rows:() => modules().map(key => ({
    number:addressOf(key), name:decoderName(key), edit:() => openDecoder(key), buttons:[],
    look:() => {
      const {model, cvs = {}, changes = []} = decoders[key] || {}, last = changes[changes.length - 1];
      return {lamps:modulePicture(), words:model ? model.model : say("type not chosen", "typ není vybraný", "Typ nicht gewählt"),
        more:last ? say(`changed on ${day(last.time)}`, `změněno ${day(last.time)}`, `geändert am ${day(last.time)}`) : Object.keys(cvs).length ? "" : say("settings not read", "nastavení není přečtené", "Einstellungen nicht gelesen")};
    }}))};
$("#tab-modules").onclick = () => showList("modules"); $("#tab-modules").hidden = isDemo;
$("#addModule").onclick = () => openDecoder(null);
let loadingDecoders = false;
function refreshDecoders() {
  if (decoderDialog && (editor || timetable)) decoderDialog.close();
  if (reading) reading();
  if (listing) listing();
  if (typeof decoderDialog?.owner === "number") followDecoder();
  if (decodersVersion !== state.programming.stored && !loadingDecoders) {
    loadingDecoders = true;
    const version = state.programming.stored;
    fetch("/decoders").then(o => o.json()).then(o => {
      decoders = {...o.locomotives}; decodersVersion = version;
      for (const [a, m] of Object.entries(o.modules)) decoders["m" + a] = m;
      if (shownList === "modules") { renderList(); refresh(); }
      if (decoderDialog?.module) followDecoder();
      if (openWhenKnown && decoders[openWhenKnown]) { const key = openWhenKnown; openWhenKnown = null; if (decoderDialog) return openDecoder(key); }
      if (decoderDialog) decoderDialog.stored();
    }).catch(() => {}).finally(() => loadingDecoders = false);
  }
  if (decoderDialog) decoderDialog.update();
}
/// Backups and types of decoders from files of the JMRI roster. Locomotives are matched by
/// the address, modules are added to the list.
async function importJmri(files) {
  const added = [], other = [], fresh = [];
  await loadCatalogue().catch(() => {});
  for (const f of files) {
    const doc = new DOMParser().parseFromString(await f.text(), "text/xml"), loco = doc.querySelector("locomotive"), type = doc.querySelector("decoder");
    const wanted = type && {family:type.getAttribute("family"), model:type.getAttribute("model")};
    const family = wanted && catalogue?.find(f => f.f === wanted.family && f.models.some(m => m.n === wanted.model));
    const values = [...doc.querySelectorAll("CVvalue")].map(e => [jmriCv(e.getAttribute("name"), family?.a), +e.getAttribute("value")])
      .filter(([cv, v]) => cv && v >= 0 && v < 256);
    const id = loco?.getAttribute("id")?.trim(), address = loco ? +loco.getAttribute("dccAddress") : 0, owner = family?.module ? "m" + address : address;
    let model = family && {maker:family.m, ...wanted}, name = decoderName(owner), error = null;
    if (family?.module) {
      // JMRI may know the module as an older version of the same type
      const cv = Object.fromEntries(values), product = [47, 48, 49, 50].reduce((n, i) => n * 256 + (cv[i] ?? NaN), 0);
      const suitable = suitableModels(cv[8], cv[7], isNaN(product) ? null : product, true);
      if (suitable.length === 1) model = {maker:suitable[0].family.m, family:suitable[0].family.f, model:suitable[0].model.n};
      if (!name) { name = id.slice(0, 60); error = await program({action:"module", address, name}); if (!error) fresh.push(owner); }
    }
    error ||= name && values.length ? await program({action:"backup", address:owner, name:`JMRI: ${id}`.slice(0, 60), values}) : say("no match", "bez shody", "keine Übereinstimmung");
    if (!error && model && !decoders[owner]?.model) await program({action:"model", address:owner, model});
    if (error) other.push(id || f.name); else added.push(name);
  }
  if (fresh.length && decoderDialog?.owner === null) openWhenKnown = fresh[0];
  toast(`${added.length ? `${say("Backups from JMRI", "Zálohy z JMRI mají", "Sicherungen aus JMRI")}: ${added.join(", ")}.` : say("No file belongs to a locomotive in the list or to a module.", "Žádný soubor neodpovídá lokomotivě v seznamu ani modulu.", "Keine Datei gehört zu einer Lok in der Liste oder zu einem Modul.")}${other.length ? ` ${say("Left out", "Vynecháno", "Ausgelassen")}: ${other.join(", ")}.` : ""}`);
}
// closed by Esc; the dialog may already be open again for another locomotive
$("#decoder").onclose = () => { if (!$("#decoder").open) decoderDialog = null; };

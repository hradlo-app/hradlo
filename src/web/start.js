"use strict";
// Start screen: the profile, the command station and what to do with them. window.rs puts this file
// into the page and fills in `start`. The page sends short messages to the window, which answers
// with a new page or calls one of the functions marked with ///.

const start = /*start*/null;
const $ = id => document.getElementById(id);
const send = text => window.ipc.postMessage(text);
const option = (value, text, selected) => new Option(text, value, false, selected);
translatePage();

// --- problems; an open dialog would hide the text on the page
function clearProblem() { $("error").textContent = $("formError").textContent = ""; }
/// A request was refused.
function showProblem(text) {
  const place = $($("dialog").open ? "formError" : "error");
  clearProblem();
  place.textContent = text;
  document.querySelectorAll("button").forEach(b => b.disabled = false);
  place.scrollIntoView({block:"nearest"});
}
/// The chosen mode did not start, most often because of the command station.
function showError(text) { editStation(); showProblem(say("It can not start: ", "Nejde spustit: ", "Start nicht möglich: ") + text); }

// --- command station
let editing = false;
const system = () => start.systems.find(s => s.id === $("system").value);
const isCable = () => !system().port;
/// The address from the fields, empty when it is not complete
const address = () => !isCable() ? $("address").value.trim() : $("serial").value && `${$("serial").value}@${$("speed").value}`;
function editStation() { editing = true; showStation(); }
function showStation() {
  editing ||= !address();
  $("fields").hidden = !editing; $("station").hidden = editing;
  $("stationName").textContent = system().name; $("stationAddress").textContent = address();
}
/// The ports of this computer, the answer to "ports"
function setPorts(ports) {
  const last = $("serial").value || start.address.split("@")[0];
  $("serial").replaceChildren(...(ports.length ? ports.map(p => option(p, p, p === last)) : [option("", say("No port found, connect the cable", "Žádný port se nenašel, zapojte kabel", "Kein Anschluss gefunden, stecken Sie das Kabel ein"), true)]));
  // another port than the last time has to be seen before the start
  editing ||= isCable() && !ports.includes(last);
  showStation();
}
function showSystem() {
  const s = system(), used = s.id === start.system;
  $("network").hidden = isCable(); $("cable").hidden = !isCable();
  if (isCable()) {
    const speed = used ? start.address.split("@")[1] : "";
    $("speed").replaceChildren(...s.speeds.map((v, i) => option(v, i ? `${v}` : `${v} ${say("(usual)", "(obvyklá)", "(üblich)")}`, `${v}` === speed)));
    send("ports");
  } else {
    // the port is added by the program when it is missing
    $("address").value = used ? start.address : "";
    const usual = s.id === "z21" ? say("The usual address is 192.168.0.111. ", "Obvyklá adresa je 192.168.0.111. ", "Die übliche Adresse ist 192.168.0.111. ") : "";
    $("address").title = usual + say(`Port ${s.port} is used unless you add another one`, `Použije se port ${s.port}, pokud nezadáte jiný`, `Port ${s.port} wird benutzt, wenn Sie keinen anderen angeben`);
  }
}
$("system").replaceChildren(...start.systems.map(s => option(s.id, s.name, s.id === start.system)));
$("system").onchange = () => { clearProblem(); showSystem(); };
$("change").onclick = () => { editStation(); $("system").focus(); };
$("reload").onclick = () => send("ports");
showSystem();
setPorts(start.ports);

// --- start
document.querySelectorAll("[data-mode]").forEach(b => b.onclick = () => {
  const mode = b.dataset.mode, a = address();
  if (!a && mode !== "simulator") return showError(isCable() ? say("choose the port of the command station", "vyberte port centrály", "wählen Sie den Anschluss der Zentrale") : say("fill in the address of the command station", "vyplňte adresu centrály", "geben Sie die Adresse der Zentrale ein"));
  clearProblem();
  document.querySelectorAll("button").forEach(x => x.disabled = true);
  send(`${mode} ${system().id} ${a || "-"}`);
});

// --- profiles of the user, called layouts in the program
const layoutRequest = request => { clearProblem(); send(`layout ${JSON.stringify(request)}`); };
const FORMS = {
  new:{title:say("New profile", "Nový profil", "Neues Profil"), ok:say("Create", "Vytvořit", "Anlegen")},
  rename:{title:say("Rename the profile", "Přejmenovat profil", "Profil umbenennen"), ok:say("Rename", "Přejmenovat", "Umbenennen")},
  delete:{title:say("Delete the profile", "Smazat profil", "Profil löschen"), ok:say("Delete", "Smazat", "Löschen")},
  // the example can not be deleted, it comes back as it was
  restore:{title:say("Restore the example", "Obnovit ukázku", "Beispiel wiederherstellen"), ok:say("Restore", "Obnovit", "Wiederherstellen")},
};
function showForm(kind) {
  const {name, example} = start.layouts.find(l => l.chosen), create = kind === "new", texts = FORMS[kind === "delete" && example ? "restore" : kind];
  clearProblem();
  $("form").dataset.kind = kind;
  $("formTitle").textContent = texts.title; $("ok").textContent = texts.ok;
  $("kinds").hidden = !create; $("names").hidden = kind === "delete"; $("question").hidden = kind !== "delete";
  $("question").textContent = example ? say(`Return the profile ${name} to its original state? Its present files are moved to the folder “deleted”.`, `Vrátit profil ${name} do původní podoby? Dosavadní soubory se přesunou do složky „deleted“.`, `Profil ${name} in den ursprünglichen Zustand zurücksetzen? Die bisherigen Dateien werden in den Ordner „deleted“ verschoben.`) : say(`Delete the profile ${name}? Its files are only moved to the folder “deleted”.`, `Smazat profil ${name}? Jeho soubory se jen přesunou do složky „deleted“.`, `Profil ${name} löschen? Die Dateien werden nur in den Ordner „deleted“ verschoben.`);
  $("name").value = create ? "" : name;
  $("kind").value = "example"; showKind();
  $("dialog").showModal();
  $({new:"kind", rename:"name", delete:"cancel"}[kind]).focus();
}
function showKind() {
  const from = $("kind").value, file = $("form").dataset.kind === "new" && from === "file";
  $("files").hidden = !file;
  $("name").title = file || from === "example" ? say("An empty field keeps the name it already has", "Prázdné pole ponechá název, který už má", "Ein leeres Feld behält den vorhandenen Namen") : "";
}
async function submitForm(event) {
  event.preventDefault();
  const kind = $("form").dataset.kind, name = $("name").value.trim(), from = $("kind").value, file = $("file").files[0];
  if (kind !== "new") return layoutRequest({do:kind, name});
  if (!name && ["empty", "copy"].includes(from)) return showProblem(say("Fill in the name of the profile", "Vyplňte název profilu", "Geben Sie den Namen des Profils ein"));
  if (from !== "file") return layoutRequest({do:from, name});
  if (!file) return showProblem(say("Choose the file", "Vyberte soubor", "Wählen Sie die Datei"));
  layoutRequest({do:from, name, text:await file.text()});
}
// a program started with one plan has no profiles
if (start.layouts) {
  $("layouts").hidden = false;
  $("layout").replaceChildren(...start.layouts.map(l => option(l.id, l.name, l.chosen)));
  if (start.layouts.some(l => l.chosen && l.example)) document.querySelector("[data-form=delete]").textContent = say("Restore…", "Obnovit…", "Wiederherstellen…");
  $("layout").onchange = e => layoutRequest({do:"choose", id:e.target.value});
  $("kind").replaceChildren(option("example", say("a small example", "malou ukázkou", "einem kleinen Beispiel")), option("empty", say("an empty plan", "prázdným plánem", "einem leeren Gleisplan")),
    option("copy", say("a copy of the chosen profile", "kopií vybraného profilu", "einer Kopie des gewählten Profils")), option("file", say("a profile or a plan from a file", "profilem nebo plánem ze souboru", "einem Profil oder Gleisplan aus einer Datei")));
  $("kind").onchange = showKind;
  $("show").onclick = () => layoutRequest({do:"show"});
  $("export").onclick = () => layoutRequest({do:"export"});
  document.querySelectorAll("[data-form]").forEach(b => b.onclick = () => showForm(b.dataset.form));
  $("cancel").onclick = () => $("dialog").close();
  $("form").onsubmit = submitForm;
  // the small menu closes as any other: by a choice, a click elsewhere and Esc
  document.addEventListener("click", e => { if (!e.target.closest("summary")) $("more").open = false; });
  $("more").onkeydown = e => { if (e.key === "Escape") { $("more").open = false; $("more").firstElementChild.focus(); } };
}

// --- new versions of the program
/// It found one or is installing it.
function showUpdate(u) {
  const state = u?.state, installing = state === "installing";
  $("version").textContent = `${say("Version", "Verze", "Version")} ${start.version}${state === "newest" ? say(" (latest)", " (nejnovější)", " (aktuell)") : ""}`;
  $("update").hidden = state !== "new" && !installing;
  $("percent").hidden = !installing; $("install").parentElement.hidden = installing;
  if (state === "new") {
    $("updateText").textContent = say(`Version ${u.version} is available`, `Je k dispozici verze ${u.version}`, `Version ${u.version} ist verfügbar`);
    const news = u.news || [], line = (tag, textContent, className = "") => Object.assign(document.createElement(tag), {textContent, className});
    $("changes").replaceChildren(...news.flatMap(n => [...(news.length > 1 ? [line("h3", say(`Version ${n.version}`, `Verze ${n.version}`, `Version ${n.version}`))] : []),
      ...n.lines.map(([kind, text]) => line(kind === "heading" ? "h4" : "p", text, kind))]));
    $("changes").hidden = !news.length;
    $("news").hidden = u.install && !!news.length;
    // a copy that the program can not replace itself
    $("install").hidden = !u.install;
    $("news").textContent = u.install ? say("What is new", "Co je nového", "Was ist neu") : say("Download…", "Stáhnout…", "Herunterladen…");
  }
  if (installing) {
    $("percent").value = u.percent;
    $("updateText").textContent = u.percent < 100 ? say(`Downloading version ${u.version}…`, `Stahuji verzi ${u.version}…`, `Version ${u.version} wird heruntergeladen…`) : say(`Installing version ${u.version}…`, `Instaluji verzi ${u.version}…`, `Version ${u.version} wird installiert…`);
    document.querySelectorAll("button,select,input").forEach(e => e.disabled = true);
  }
}
$("install").onclick = () => { clearProblem(); send("update install"); };
$("news").onclick = () => send("update page");

// --- settings
$("settings").onclick = () => { $("more").open = false; $("settingsDialog").showModal(); };
$("about").onclick = () => { $("more").open = false; showAbout($("aboutDialog"), start.about); };
$("updates").checked = start.updates;
$("updates").onchange = e => send(`update ${e.target.checked ? "on" : "off"}`);
$("lan").checked = start.lan;
$("lan").onchange = e => { showTablet(); send(`lan ${e.target.checked ? "on" : "off"}`); };
function showTablet() { $("tablet").hidden = !$("lan").checked; const {address, code, qr} = start.tablet; [address, `${code.slice(0, 3)} ${code.slice(3)}`].forEach((t, i) => $("tablet").querySelectorAll("b")[i].textContent = t); $("qr").replaceChildren(...(qr ? [qrPicture(qr)] : [])); $("qr").hidden = $("qrLater").hidden = !$("lan").checked || !qr; }
showTablet();

// --- language, the same one as in the panel
$("language").value = document.documentElement.lang;
$("language").onchange = e => send(`language ${e.target.value}`);

if (start.problem) showProblem(start.problem);
showUpdate(start.update);
// the answer may have come while this page was being loaded
send("update state");

"use strict";
// What another device needs to open the panel. Only the computer with Hradlo gets an
// answer, and only when control from other devices is allowed.

async function tabletAccess(action) {
  try {
    const o = await fetch("/tablet", action ? {method:"POST", headers:{"X-Hradlo-Panel":"1"}, body:action} : {});
    return o.ok ? await o.json() : null;
  } catch { return null; }
}
async function openTablet() {
  const access = await tabletAccess(), o = $("#dialog");
  if (!access) return toast(say("The program does not respond.", "Program neodpovídá.", "Das Programm antwortet nicht."));
  const address = html("b"), code = html("b"), picture = html("div");
  const show = a => { address.textContent = a.address; code.textContent = `${a.code.slice(0, 3)} ${a.code.slice(3)}`; picture.replaceChildren(...(a.qr ? [qrPicture(a.qr)] : [])); };
  show(access);
  o.replaceChildren(html("form", {className:"tablet", method:"dialog"}, html("h3", {textContent:say("Control from other devices", "Ovládání z dalších zařízení", "Steuerung von weiteren Geräten")}),
    html("p", {textContent:say("Point the camera of the device at the QR code, or open the address and enter the code.", "Namiřte na QR kód fotoaparát zařízení, nebo otevřete adresu a zadejte kód.", "Richten Sie die Kamera des Geräts auf den QR-Code oder öffnen Sie die Adresse und geben Sie den Code ein.")}), picture,
    html("p", {}, html("span", {textContent:say("Address", "Adresa", "Adresse")}), address),
    html("p", {}, html("span", {textContent:say("Code", "Kód", "Code")}), code),
    html("p", {textContent:say("Every new device enters the code once. After the next start of Hradlo the code is different, the devices stay signed in.", "Každé nové zařízení zadá kód jednou. Po dalším spuštění Hradla je kód jiný, zařízení zůstanou přihlášená.", "Jedes neue Gerät gibt den Code einmal ein. Nach dem nächsten Start von Hradlo ist der Code anders, die Geräte bleiben angemeldet.")}),
    html("div", {className:"actions"}, html("button", {type:"button", textContent:say("Sign out all devices", "Odhlásit všechna zařízení", "Alle Geräte abmelden"), onclick:async () => {
      const a = await tabletAccess("forget");
      if (a) show(a);
      toast(a ? say("All devices are signed out and the code is new.", "Všechna zařízení jsou odhlášená a kód je nový.", "Alle Geräte sind abgemeldet und der Code ist neu.") : say("The program does not respond.", "Program neodpovídá.", "Das Programm antwortet nicht."));
    }}), html("button", {className:"primary", textContent:say("Close", "Zavřít", "Schließen")}))));
  o.showModal();
}
$("#tablet").onclick = openTablet;
tabletAccess().then(a => $("#tablet").hidden = !a);

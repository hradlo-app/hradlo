# Úvodní obrazovka

Vyberte profil. Potom vyberte jeden ze dvou režimů:

- **Simulátor** pohybuje simulovanými vlaky na plánu profilu. Centrálu nepotřebuje.
- **Řídit kolejiště** se připojí k centrále. Kolejiště smí řídit jen jeden program. Všechny ostatní
  nejdřív ukončete. Po připojení se nic nepohne, dokud nedáte povel.

![Úvodní obrazovka s profilem, simulátorem a skutečným kolejištěm](../../images/cs/start.webp)

Když už kolejiště na stejném LocoNetu řídí jiné Hradlo, druhé Hradlo panel neotevře. Ukáže zprávu
„Kolejiště řídí jiné Hradlo“ a neposílá žádné povely. Když chcete kolejiště řídit i z druhého
počítače:

1. Na prvním počítači klikněte na „Další zařízení“. Hradlo ukáže adresu a kód. Když tam tlačítko
   není, zapněte „Povolit ovládání z dalších zařízení“, viz níže.
2. Na druhém počítači zadejte adresu a klikněte na „Otevřít panel“. V prohlížeči se otevře panel
   prvního počítače.
3. Zadejte kód.

Když je první Hradlo zavřené, klikněte na „Zkusit znovu“. Kolejiště pak řídí druhé Hradlo.

Druhé Hradlo nepozná tyto programy a systémy:

- jiné programy než Hradlo
- Hradlo do verze 0.2.8
- centrály bez LocoNetu

Když chcete kolejiště řídit z více počítačů, spusťte Hradlo jen na jednom z nich. Na ostatních
počítačích otevřete jeho panel v prohlížeči. Viz „Povolit ovládání z dalších zařízení“ níže.

Centrála profilu je napsaná nad „Řídit kolejiště“. Její druh a adresu ukáže tlačítko „Změnit…“.
Hradlo je ukáže samo v těchto případech:

- Adresa chybí.
- Hradlo nenajde port USB.
- Připojení se nepodaří.

![Výběr centrály a její adresa](../../images/cs/station.webp)

„Nastavení…“ obsahuje:

- **Povolit ovládání z dalších zařízení**: Další zařízení ve vaší síti mohou otevřít panel na
  adrese, kterou tam vidíte. Nastavení platí od příštího spuštění simulátoru nebo řízení. Zůstane
  zapnuté, dokud ho nevypnete.
- **Hledat po spuštění novou verzi**: Viz [Instalace a aktualizace](installation.md).

![Nastavení s adresou a kódem pro další zařízení](../../images/cs/devices.webp)

Takhle připojíte zařízení:

1. Otevřete adresu v prohlížeči zařízení.
2. Zadejte šestimístný kód. Hradlo ho ukazuje v nastavení a na panelu pod „Další zařízení“.

Můžete také namířit fotoaparát zařízení na QR kód. QR kód obsahuje adresu i kód.

Kód ukazuje Hradlo jen na svém počítači. Každé zařízení potřebuje kód jen jednou. Po každém spuštění
Hradla je kód jiný, ale zařízení zůstanou přihlášená. Po pěti špatných kódech Hradlo jednu minutu
žádný kód nepřijme. Když mají všechna zařízení zadat nový kód, klikněte pod „Další zařízení“ na
„Odhlásit všechna zařízení“.

Spojení není šifrované. Používejte ho jen v síti, které důvěřujete. Neotvírejte ho do internetu.

Zpět na úvodní obrazovku se vrátíte klávesou Esc na panelu. Můžete také kliknout na tři tečky
(„Více“) a potom na „Úvodní obrazovka“. Hradlo se vás nejdřív zeptá. Potom zastaví všechny vlaky a
zruší všechny jízdní cesty. Totéž se stane, když Hradlo ukončíte.

V těchto případech dělá Esc něco jiného:

- Když vybíráte cíl cesty, Esc zruší výběr.
- Když v úpravě plánu kreslíte kolej, Esc tuto kolej zruší.
- Když je otevřený jízdní řád, Esc ho zavře.

Po spuštění ukazuje Hradlo tři sekundy svoje logo. Logo přeskočíte klávesou nebo kliknutím. Když
máte v systému zapnuté omezení pohybu, Hradlo logo neukáže.

## Jazyk

Hradlo vybere svůj jazyk podle jazyků vašeho systému:

- česky, když je mezi nimi čeština
- německy, když je němčina před angličtinou
- anglicky ve všech ostatních případech

Jazyk můžete změnit na úvodní obrazovce a na panelu pod třemi tečkami („Více“). Změna platí pro
všechny otevřené stránky. Hradlo si ji pamatuje. Názvy ve vašem plánu Hradlo nepřekládá. V němčině
zůstávají anglicky názvy nastavení, která má jen jeden model dekodéru.

## Vzhled plánku

Plánek může vypadat jako ovládací pult skutečné železnice. Vzhled vyberete na panelu pod třemi
tečkami („Více“). Každé zařízení má svůj vzhled.

Co znamenají barvy a značky, zjistíte kliknutím na „Legenda“ vpravo nad plánkem. Legenda se otevře
vedle plánku a používá zvolený vzhled. Ukazuje jen značky, které váš plánek může mít. Dalším
kliknutím na „Legenda“ ji zavřete.

| Vzhled | Volná kolej | Vlaková cesta | Posunová cesta | Obsazeno | Blikající snímač, cesta s poruchou |
|---|---|---|---|---|---|
| JOP (Česko) | šedá | zelená | bílá | červená | oranžová |
| Reléový pult (ČSD) | nesvítí | bílá | bílá | červená | oranžová |
| ESTW (Německo) | žlutá | zelená | modrá | červená | růžová |
| IECC (Velká Británie) | šedá | bílá | bílá | červená | oranžová |

![Vzhled JOP](../../images/cs/jop.webp)
![Vzhled Reléový pult](../../images/cs/desk.webp)
![Vzhled ESTW](../../images/cs/estw.webp)
![Vzhled IECC](../../images/cs/iecc.webp)

Když návěstidlo povoluje jízdu, je zelené. Když ukazuje stůj, je v JOP šedé a na
reléovém pultu bílé. V ostatních dvou vzhledech je červené. V JOP je návěstidlo bílé, když dovoluje
posun. Při přivolávací návěsti bíle bliká.

V ESTW je návěstidlo bílé, když dovoluje posun. Při přivolávací návěsti je červené s bílým okrajem.
Kolej bez snímače je bílá. Čísla vlaků jsou žlutá.

V IECC je návěstidlo žluté, když ukazuje výstrahu. Stožár návěstidla je bílý, když od něj vede
postavená cesta, i dřív, než návěstidlo povolí jízdu. Když dovoluje posun nebo ukazuje přivolávací
návěst, je červené s bílým okrajem.

Barvy kolejí, cest a návěstidel v JOP odpovídají požadavkům ZTP 5/2000, vydání IV. Něco je jinak,
například čísla vlaků na trati jsou přímo v koleji a porucha je oranžová. V postavené cestě je červená
jen dráha vlaku. ESTW a IECC odpovídají příručkám simulátorů stavědel, reléový pult fotografiím
skutečných pultů.

Na reléovém pultu je návěstidlo tlačítko v koleji. Žárovky a název jsou vedle koleje, vpravo ve
směru jízdy. Návěstidlo má tyto žárovky:

- jednu bílou žárovku pro posun
- zelenou a bílou, když návěstidlo povoluje i posun (na stůj nesvítí)
- zelenou, červenou, žlutou a bílou u všech ostatních návěstidel

Žlutá spolu se zelenou znamená omezení. Přesnou návěst ukazuje záložka „Návěstidla“.

## Zvuky

Jeden krátký zvuk oznámí, že se přestavila výhybka, návěstidlo nebo točna. Dva tóny oznámí poruchu
vlaku nebo ztrátu spojení. Zvuky vypnete pod třemi tečkami („Více“) volbou „Zvuky“. Každé zařízení
má svoje nastavení. Prohlížeč přehrává zvuky až po vašem prvním kliknutí na stránku.

## Okno

Okno se otevře ve stejné velikosti jako minule. Platí to i pro maximalizované okno a celou
obrazovku.

## O aplikaci

Okno „O aplikaci“ ukazuje verzi, systém a licenci. Má také odkazy na web, na zdrojový kód a na
stránku pro hlášení chyb. Tlačítko je na úvodní obrazovce a na panelu pod třemi tečkami („Více“).

Když hlásíte chybu, klikněte na „Kopírovat“ a vložte verzi a systém do svého hlášení.

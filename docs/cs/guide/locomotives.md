# Lokomotivy a vagony

## Přidání lokomotivy

1. Klikněte na „+“ nad seznamem lokomotiv.
2. Vyplňte jméno a DCC adresu.
3. Klikněte na „Uložit“.

Když adresu neznáte, nechte ji Hradlo přečíst:

1. Zastavte všechny vlaky.
2. Na programovací kolej postavte jen novou lokomotivu.
3. Klikněte na „Přečíst dekodér“. Hradlo adresu vyplní.

Když má stejnou adresu lokomotiva v seznamu, Hradlo napíše její jméno. Tato funkce potřebuje
centrálu, která vrací přečtené hodnoty.

## Lokomotivy z centrály Märklin

Central Station 2 nebo 3 umí poslat svůj seznam lokomotiv:

1. Klikněte na „+“ nad seznamem lokomotiv.
2. Klikněte na „Načíst z centrály“.
3. Vyberte lokomotivu. Hradlo vyplní jméno, dekodér a adresu.
4. Klikněte na „Uložit“.

Dekodér DCC, Motorola nebo mfx můžete vybrat i sami. Adresa lokomotivy mfx je číslo, které jí
přidělila Central Station (SID). Lokomotivy Motorola mají jen funkce F0 až F4. Programovat umí
Hradlo jen dekodéry DCC.

## Číslo vlaku

Lokomotiva může mít číslo svého vlaku, například „Os 3712“:

1. Klikněte v řádku lokomotivy na „…“ a potom na „Upravit lokomotivu“.
2. Vyplňte „Číslo vlaku“.
3. Klikněte na „Uložit“.

Plánek a odjezdová tabule pak ukazují toto číslo místo jména. Seznam lokomotiv a ovladač ukazují
jméno i číslo. Hlášky používají jméno lokomotivy.

## Rychlosti a časy zastavení

Každá lokomotiva má vlastní rychlosti a časy zastavení. Používá je její jízdní řád i „Poslat…“.

1. Klikněte v řádku lokomotivy na „…“ a potom na „Upravit lokomotivu“.
2. Na záložce „Jízda“ nastavte rychlost ve stanicích a rychlost na trati.
3. V „Časy zastavení“ zadejte sekundy od vjezdu na kolej do zastavení.
4. Klikněte na „Uložit“.

Kolej může mít jiný čas zleva a jiný zprava. Když změníte rychlost ve stanicích, Hradlo časy
přepočítá. Bez [změřené rychlosti](#měření-rychlosti) je to jen odhad. Staré časy ponecháte tlačítkem
„Nechat původní časy“.

Plány ze starších verzí mají tyto hodnoty v jízdních řádech. Hradlo je přesune k lokomotivám. Když měl
jízdní řád pro stejnou kolej a stranu dva časy, Hradlo použije kratší a řekne vám to. Správný čas pak
vyberte v „Upravit lokomotivu“.

![Záložka „Jízda“: rychlosti a časy zastavení](../../images/cs/driving.webp)

## Údaje o modelu

Hradlo může uchovat údaje o modelu: řadu a číslo, dopravce, epochu, výrobce, katalogové číslo a
poznámku. Na jízdu nemají vliv.

1. Klikněte v řádku lokomotivy na „…“ a potom na „Upravit lokomotivu“.
2. Klikněte na záložku „Model“ a vyplňte, co chcete uchovat.
3. Klikněte na „Uložit“.

## Kde lokomotiva stojí

Snímač hlásí, že je kolej obsazená. Nehlásí, která lokomotiva na ní je. Řekněte proto Hradlu, kde
lokomotiva stojí:

1. Klikněte v řádku lokomotivy na „…“ a potom na „Kde stojí…“.
2. Klikněte v plánku na kolej.

Plánek pak na této koleji ukazuje jméno lokomotivy. Když lokomotivu řídíte ručně, jméno se s ní
posouvá do dalších úseků. Posune se i na točnu, která má snímač.

U vlaku na výchozí koleji jeho jízdního řádu to dělat nemusíte. V automatickém provozu zná Hradlo
polohu každého vlaku.

Otazník za jménem znamená, že si Hradlo není jisté. Například:

- Vedle stejného úseku jely dvě lokomotivy najednou.
- Snímač lokomotivu nevidí déle než 4 sekundy.
- Hradlo bylo zavřené a lokomotiva teď může stát jinde.

Polohu opravíte stejnými dvěma kroky. Když jste lokomotivu sundali z kolejiště, klikněte místo na
kolej na „Není na kolejišti“.

V simulátoru tyto kroky přemístí samotnou lokomotivu. „Není na kolejišti“ ji odebere a její kolej se
uvolní. Zpátky ji postavíte kliknutím na volnou kolej. Lokomotivu nejdřív zastavte.

Jméno je jen pro vaši informaci. Jízdní cesty a automatický provoz se řídí snímači.

## Více lokomotiv v jednom vlaku

K lokomotivě můžete přivěsit další. Klikněte v jejím řádku na „…“ a potom na „Upravit lokomotivu“.
První lokomotiva pak vlak vede. Všechny společně převezmete, řídíte, zastavíte a pustíte. Platí to
pro ruční řízení i pro jízdní řády. Každá přivěšená lokomotiva má tato nastavení:

- **otočená opačně**: Lokomotiva stojí obráceně než první.
- **rychlost v procentech**: Lokomotiva je pomalejší nebo rychlejší než první.
- **stejné funkce**: Lokomotiva používá stejné funkce jako první.

Přivěšenou lokomotivu nemůžete řídit samostatně. Když centrála předá některou z nich jinému
ovladači, celý vlak zastaví a Hradlo ho pustí. Přivěšení můžete změnit, jen když vlak nikdo neřídí.
Dekodéry Hradlo nemění. Přivěšení proto funguje s každou centrálou.

![Nastavení lokomotivy: jméno, adresa, ikona a přivěšená lokomotiva](../../images/cs/vehicle.webp)

## Vagony s dekodérem

Vagon, například s osvětlením, přidáte tlačítkem „+“ nad seznamem. V poli „Druh“ vyberte „Vagon
s dekodérem“. Vagon má jméno, adresu,
ikonu a popisky funkcí. Řídit ho nemůžete. Jeho řádek je pod lokomotivami. Má tlačítka nejvíc pro
tři funkce s popiskem. Všechny funkce uvidíte přes „…“ a „Funkce“. Používat je může i
[pravidlo](rules.md). Dekodér vagonu můžete také programovat.

V poli „Jede s lokomotivou“ vyberte lokomotivu, která vagon táhne. Zaškrtnuté funkce jsou zapnuté,
dokud tuto lokomotivu řídíte vy nebo jízdní řád. Na vlak nemá vagon žádný vliv. Když centrála vagon
ztratí, vlak jede dál. ECoS řídí jen dekodéry, které má ve vlastním seznamu.

![Nastavení vagonu s dekodérem](../../images/cs/wagon.webp)

## Měření rychlosti

Hradlo umí změřit skutečnou rychlost lokomotivy:

1. Klikněte v řádku lokomotivy na „…“ a potom na „Rychlost a zastavování“.
2. Klikněte na „Změřit rychlost…“.
3. Klikněte v plánku na cíl. Trasa musí vést přes trať bez výhybek.
4. Změřte délky kolejí metrem a zadejte je. Výsledek je jen tak přesný jako tyto délky.
5. Vyberte nejvyšší rychlost a spusťte měření. Zůstaňte u lokomotivy.

Lokomotiva jede několikrát tam a zpátky. Každá jízda je rychlejší, až do nejvyšší rychlosti. Platí
všechny pojistky jako u běžného vlaku. Když kliknete na „Ukončit měření“, lokomotiva dokončí jízdu a
zastaví. Výsledky nad staniční rychlostí mohou být o pár procent nižší, protože lokomotiva na
měřeném úseku zrychluje.

Po měření ukazuje ovladač rychlost skutečného vlaku v km/h. Použije
[měřítko kolejiště](layout-plan.md#měřítko-kolejiště). Bez
měřítka ukazuje cm/s. Když změníte [rychlost ve stanicích](#rychlosti-a-časy-zastavení),
Hradlo spočítá nové časy zastavení ze změřených rychlostí.

## Zastavení na správném místě

Po měření se Hradlo zeptá, kde lokomotiva zastavila:

1. Zadejte vzdálenost od začátku koleje k čelu lokomotivy.
2. Zadejte, jak daleko od konce koleje má lokomotiva zastavit.
3. Klikněte na „Spočítat časy“. Hradlo ukáže staré a nové časy.
4. Zaškrtněte časy, které chcete změnit. Potom klikněte na „Použít zaškrtnuté časy“.
5. První jízdu s novými časy sledujte.

Pro tuto funkci zadejte v úpravě plánu délky kolejí.

## Najeté hodiny a čištění

Najeté hodiny uvidíte v řádku lokomotivy přes „…“ a „Upravit lokomotivu“. Záložka „Údržba“ je ukazuje
celkem a od posledního čištění kol. Po vybraném počtu hodin je v seznamu vedle jména „vyčistit
kola“. Na začátku je pro všechny lokomotivy nastaveno 10 hodin, 0 znamená nikdy. Po čištění kol klikněte na „Vyčištěno“.
Simulátor počítá vlastní hodiny.

## Záznamy o údržbě

Hradlo může uchovat seznam prací na lokomotivě, například mazání nebo nové bandáže:

1. Klikněte v řádku lokomotivy na „…“ a potom na „Upravit lokomotivu“.
2. Na záložce „Údržba“ napište, co se udělalo.
3. Klikněte na „Přidat záznam“. Hradlo doplní datum a najeté hodiny.

Záznam odstraníte kliknutím na „Smazat“ a potom na „Opravdu smazat?“. Simulátor má vlastní záznamy.

# Lokomotivy a vagony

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

![Nastavení lokomotivy: jméno, ikona, funkce a přivěšená lokomotiva](../../images/cs/vehicle.webp)

## Vagony s dekodérem

Vagon, například s osvětlením, přidáte tlačítkem „Přidat“ nad seznamem. Vagon má jméno, adresu,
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
4. Změřte délky úseků metrem a zadejte je. Výsledek je jen tak přesný jako tyto délky.
5. Vyberte nejvyšší rychlost a spusťte měření. Zůstaňte u lokomotivy.

Lokomotiva jede několikrát tam a zpátky. Každá jízda je rychlejší, až do nejvyšší rychlosti. Platí
všechny pojistky jako u běžného vlaku. Když kliknete na „Ukončit měření“, lokomotiva dokončí jízdu a
zastaví. Výsledky nad staniční rychlostí mohou být o pár procent nižší, protože lokomotiva na
měřeném úseku zrychluje.

Po měření ukazuje ovladač rychlost skutečného vlaku v km/h. Použije měřítko, které tam vyberete. Bez
měřítka ukazuje cm/s. Když [pošlete vlak na kolej](automatic-operation.md#poslání-vlaku-na-kolej)
jinou rychlostí, Hradlo spočítá nový čas zastavení ze změřených rychlostí.

## Zastavení na správném místě

Po měření se Hradlo zeptá, kde lokomotiva zastavila:

1. Zadejte vzdálenost od začátku koleje k čelu lokomotivy.
2. Zadejte, jak daleko od konce koleje má lokomotiva zastavit.
3. Klikněte na „Spočítat časy“. Hradlo ukáže staré a nové časy jízdního řádu.
4. Zaškrtněte časy, které chcete změnit. Potom klikněte na „Použít zaškrtnuté časy“.
5. První jízdu s novými časy sledujte.

Pro tuto funkci zadejte v úpravě plánu délky kolejí.

## Najeté hodiny a čištění

„Servis“ je nad seznamem lokomotiv. U každé lokomotivy ukazuje najeté hodiny, celkem a od posledního
čištění kol. Po vybraném počtu hodin tlačítko zežloutne. Ukáže pak, kolik lokomotiv potřebuje
servis. Na začátku je nastaveno 10 hodin, 0 znamená nikdy. Po čištění kol klikněte na „Vyčištěno“.
Simulátor počítá vlastní hodiny.

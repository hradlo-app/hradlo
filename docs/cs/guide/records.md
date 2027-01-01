# Hlášení a záznamy

## Povely centrále

Záložka „Povely centrále“ je vedle hlášení. Ukazuje všechny povely Hradla slovy i jako přesné bajty.
Může ukazovat i odpovědi centrály.

![Povely poslané centrále, slovy i jako bajty](../../images/cs/commands.webp)

## Záznam provozu

Hradlo zaznamenává, co se děje a kdy. Záznam obsahuje hlášení, požadavky uživatele a zprávy pro
centrálu a od ní. Soubory jsou ve složce `layout.logs` [profilu](profiles.md). Každý den má vlastní
soubor, například `2026-12-24.txt`. Simulátor má vlastní soubory, například
`2026-12-24-simulator.txt`. Soubory starší než 14 dní Hradlo smaže. Když soubor dosáhne 20 MB,
Hradlo do něj přidává jen hlášení a požadavky.

Takhle nahlásíte závadu:

1. Klikněte nad hlášeními na „Uložit záznam“. Hradlo zapíše jeden soubor do složky
   `layout.logs/reports`.
2. Tento soubor přiložte ke svému hlášení.

Soubor obsahuje konec záznamu, stav kolejiště a plán. Jsou v něm tedy názvy z vašeho plánu a adresa
centrály ve vaší síti. Hradlo soubor nikam neposílá.

## Statistiky

Hradlo počítá, co se na kolejišti děje. Uvidíte to, když kliknete na tři tečky („Více“) a potom na
„Statistiky“. Okno má tři záložky:

- **Přehled**: Délka kolejí, nejdelší kolej, stanice a vzdálenost, kterou ujely vlaky.
- **Koleje**: Kolikrát přijel vlak, jak dlouho byla kolej obsazená a krátké výpadky kontaktu.
- **Výhybky**: Kolikrát se každá výhybka přestavila.

![Okno Statistiky](../../images/cs/statistics.webp)

Tabulku seřadíte kliknutím na záhlaví sloupce. Mnoho výpadků na jedné koleji ukazuje, kde vyčistit
koleje.

Když vyberete měřítko, přehled ukáže i délky ve skutečnosti. Hradlo zná jen délky, které zadáte v
úpravě plánu.

Když chcete počítat od nuly, klikněte na „Vynulovat“ a potom na „Opravdu vynulovat?“. Najeté
hodiny lokomotiv zůstanou. Simulátor má vlastní čísla.

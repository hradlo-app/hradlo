# Programování dekodérů

Nastavení dekodéru otevřete takto:

1. Klikněte v řádku lokomotivy na „…“ a potom na „Upravit lokomotivu“.
2. Klikněte na „Programování…“. Když jste něco změnili, Hradlo to nejdřív uloží.

Stránka „Přehled“ obsahuje nastavení, která mají všechny dekodéry:

- rozjezd, zrychlení, brzdění a nejvyšší rychlost
- směr
- adresa
- jakékoli jednotlivé CV

Změny zapíše Hradlo do dekodéru, až když je potvrdíte.

![Nastavení dekodéru přečtené z lokomotivy](../../images/cs/decoder.webp)

Když Hradlo zná typ dekodéru, ukáže další stránky, například motor, tabulku rychlostí, funkce,
světla a zvuk. Katalog obsahuje asi 3 900 modelů z 829 řad. Typ na programovací koleji zjistíte
tlačítkem „Poznat“. Typ podle názvu vyberete tlačítkem „Vybrat“. U některých dekodérů můžete obnovit
i hodnoty z výroby.

- **Na programovací koleji**: Postavte tam jen vybranou lokomotivu. Hradlo nejdřív zkontroluje její
  adresu, aby nezapsalo do nesprávné lokomotivy. Každou hodnotu přečte před změnou a znovu po změně.
- **Na trati**: Hradlo může hodnoty zapisovat, ale nemůže je číst. Adresu tam nemůžete změnit.
- Před programováním zastavte všechny vlaky a pozastavte automatický provoz.
- Staré hodnoty Hradlo uchová, takže změnu můžete vzít zpět. Zálohu můžete porovnat s dekodérem a
  obnovit.
- Hodnoty můžete načíst z jiného programu. Hradlo čte soubory `.xml` ve složce `roster` tohoto
  programu. Lokomotivu najde podle adresy a převezme i typ jejího dekodéru.

Hodnoty a zálohy jsou vedle plánu v souboru `layout.decoders.json`. Číst hodnoty můžete, jen když je
centrála vrací.

## Moduly příslušenství

Moduly výhybek a návěstidel ukazuje záložka „Moduly“ vedle seznamu lokomotiv. Modul přidáte takto:

1. Odpojte lokomotivy a kolej od výstupu pro programovací kolej.
2. Na tento výstup připojte jen modul. Připojte napájení modulu.
3. Klikněte na záložku „Moduly“ a potom na „+“.
4. Zadejte název a adresu modulu, nebo načtěte jeho soubory.

Když adresu neznáte, klikněte na „Co je na programovací koleji?“. Nastavení modulu změníte tlačítkem
„Upravit“ v jeho řádku.

Na trati Hradlo do modulů nikdy nezapisuje. Moduly, které se programují přes LocoNet, Hradlo
nepodporuje.

## Katalog

Katalog neobsahuje CV, která potřebují zvláštní přístup dekodérů TCS WOW. Když text katalogu nemá
překlad, zůstane anglicky.

Katalog je soubor `data/decoders/definitions.bin`. Jeho licence je GNU General Public License
verze 2. Původ a aktualizaci katalogu popisuje soubor
[data/decoders/README.md](https://github.com/hradlo-app/hradlo/blob/main/data/decoders/README.md).
Bez katalogu ukazuje Hradlo jen stránku společnou pro všechny dekodéry.

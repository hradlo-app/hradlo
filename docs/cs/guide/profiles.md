# Profily

Hradlo neobsahuje žádné vlastní kolejiště. Každé kolejiště je profil ve vlastní složce ve vašem
počítači. Profil vybíráte na úvodní obrazovce.

Profil „Ukázka“ je v seznamu vždy. Je to malé kolejiště se třemi stanicemi a čtyřmi vlaky. Když nová
verze Hradla přinese novou ukázku, Hradlo tento profil aktualizuje. Pokud jste ukázku změnili, Hradlo
vám váš profil nechá jako „Ukázka (předchozí)“ a přidá novou. Původní ukázku vrátíte přes „Další“
a „Obnovit…“.

Nový profil založíte tlačítkem „Nový…“. Každý profil má vlastní název. Nový profil začíná jednou z
těchto možností:

- ukázkou
- prázdným plánem
- kopií vybraného profilu, na které můžete bezpečně zkoušet změny
- souborem, například z jiného počítače

Další akce s vybraným profilem jsou pod „Další“.

![Nový profil začíná ukázkou, prázdným plánem, kopií nebo souborem](../../images/cs/profile.webp)

| Systém | Složka s profily |
|---|---|
| macOS | `~/Library/Application Support/Hradlo/profiles` |
| Windows | `%APPDATA%\Hradlo\profiles` |
| Linux | `~/.config/Hradlo/profiles` |

Složku profilu otevřete přes „Další“ a „Zobrazit soubory“. Složka obsahuje:

- plán `layout.json` a jeho předchozí verzi `layout.backup.json`
- hodnoty dekodérů
- obrázky a najeté hodiny lokomotiv
- polohy vlaků
- [záznam provozu](records.md#záznam-provozu)

„Smazat…“ profil nevymaže. Přesune ho do složky `deleted` vedle složky `profiles`. Staré verze
Hradla znaly jen jedno kolejiště. Hradlo z něj samo vytvoří profil.

Takhle zkopírujete profil do jiného počítače:

1. Klikněte na „Další“ a potom na „Uložit do jednoho souboru“. Hradlo zapíše soubor `.hradlo` do
   složky se staženými soubory.
2. Zkopírujte tento soubor do druhého počítače.
3. Na druhém počítači klikněte na „Nový…“ a vyberte soubor.

Soubor obsahuje plán, hodnoty dekodérů s jejich zálohami, obrázky a údaje o lokomotivách. Neobsahuje
polohy vlaků a záznamy. Soubor si můžete nechat i jako zálohu.

**Simulátor používá kolejiště vybraného profilu.** Každou změnu plánu v něm můžete vyzkoušet hned po
uložení. Délky kolejí počítá simulátor z kresby a z časů v jízdních řádech. Vlaky proto zastavují
přibližně na správném místě. Časy pro skutečné kolejiště upravte na skutečném kolejišti.

V úpravě plánu můžete také vyplnit skutečnou délku úseku („Délka v cm“). Simulátor pak použije tuto
délku.

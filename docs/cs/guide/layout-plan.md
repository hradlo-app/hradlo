# Plán kolejiště

Koleje, výhybky, návěstidla, nápisy a lokomotivy upravujete přímo v aplikaci. Úpravu plánu otevřete
přes „Více“ a „Upravit plán“.

![Úprava plánu s vybranou výhybkou a jejími vlastnostmi](../../images/cs/editor.webp)

Když se jedna výhybka přestavuje na špatnou stranu, vyberte ji v úpravě plánu. Potom zaškrtněte
„Obráceně zapojená“. U návěstidla je v úpravě plánu tabulka povelů. Tyto povely posílá Hradlo beze
změny.

## Koleje a výhybky v úpravě plánu

Takhle nakreslíte kolej:

1. Klikněte na „+ Kolej“.
2. Klikejte do plánku bod po bodu.
3. Kolej dokončíte dvojklikem na její poslední bod.

Výhybku přidáte tak, že kliknete na „+ Výhybka“ a potom do plánku. Koleje dokreslete aspoň ke koncům
značky výhybky. Dvě výhybky můžete dát i přímo k sobě. Když se jejich ramena dotýkají, Hradlo je
spojí.

Vybranou výhybku, návěstidlo nebo kolej otočíte klávesou `R`. Návěstidlo pak platí pro opačný směr.
Kolej se otočí o 90 stupňů.

Plán můžete nejdřív nakreslit a čísla snímačů zadat později. V úpravě plánu Hradlo zvýrazní každou
kolej, která nemá číslo snímače. Když není nic vybrané, formulář ukazuje, kolik takových kolejí
zbývá.

## Výhybky, snímače, návěstidla a osvětlení

Záložky vedle seznamu lokomotiv ukazují všechny výhybky, snímače, návěstidla a světla. V každém
řádku je stav a tlačítka. Výhybku, snímač nebo návěstidlo otevřete v úpravě plánu tlačítkem
„Upravit“ nebo dvojklikem na řádek. U snímače řádek ukazuje i počet změn a krátkých výpadků od
spuštění.

Když snímač ztrácí kontakt, nastavte jeho úseku v úpravě plánu zpoždění. Volba se jmenuje „Uvolnění
brát po“. Nejvíc je 60 s. Úsek pak zůstane obsazený, dokud snímač tak dlouho nehlásí volno. Zpoždění
do 4 s vlaky nezdrží, protože cesta před uvolněním vždy čeká 4 s.

Záložka „Snímače“ počítá i výpadky, které zpoždění skryje. Zpoždění pro „obsazeno“ neexistuje,
protože vlaky by pak zastavovaly pozdě.

## Osvětlení

Záložka „Osvětlení“ ukazuje světla kolejiště, například pouliční lampy. Světlo přidáte tlačítkem
„Přidat“. Zadejte název a adresu výstupu na modulu příslušenství. Světla a výhybky používají stejný
rozsah adres. Dokud centrála nenahlásí jiný stav, Hradlo ukazuje poslední známý. Po spuštění
neposílá Hradlo světlu žádný povel.

Když zaškrtnete „Podle modelového času“, zadejte čas rozsvícení a čas zhasnutí. Zadejte například
18:00 a 6:00. Po spuštění pak Hradlo nastaví světlo podle aktuálního [modelového
času](automatic-operation.md#odjezdy-podle-hodin). Když světlo rozsvítíte nebo zhasnete ručně,
zůstane tak do svého dalšího času.

![Záložka Osvětlení](../../images/cs/lights.webp)

## Točny a přesuvny

Takhle přidáte točnu:

1. V úpravě plánu klikněte na „+ Točna“. Potom klikněte v plánku na střed točny.
2. Nakreslete koleje až k okraji točny. Objeví se v jejích vlastnostech.
3. Ke každé koleji zadejte povel, kterým k ní most přijede. Adresu a polohu určuje dekodér točny.
4. Podle potřeby zadejte povel pro druhý konec mostu. Místo toho můžete zadat jeden povel pro
   půlotáčku točny.
5. Zadejte „Nejdelší doba otáčení“. Tak dlouho po povelu počítá Hradlo s tím, že se most pohybuje.

Když zaškrtnete „Přesuvna“, most se posouvá do strany a neotáčí se.

![Točna se třemi kolejemi v úpravě plánu](../../images/cs/turntable.webp)

Když na panelu kliknete na kolej u točny, most k ní přijede. Když na kolej kliknete znovu, přijede k
ní druhý konec mostu. Konce mostu rozlišuje značka. Stejné funkce má záložka „Výhybky“. Po spuštění
a po ztrátě spojení nezná Hradlo polohu mostu až do prvního povelu.

Když vlak stojí přes okraj mostu, může při pohybu mostu vykolejit. V těchto případech se proto
Hradlo nejdřív zeptá:

- Most i kolej u mostu jsou obsazené.
- Kolej u mostu je obsazená a most nemá snímač.
- Hradlo nezná polohu mostu a žádný snímač nehlásí, že je most volný.

Jízdní cesty a automatické vlaky končí na poslední koleji před točnou. Na most vjíždějte ručně.

## Uspořádání panelu

Tyto funkce jsou v záhlaví pod „Více“:

- úprava plánu
- odjezdová tabule
- vzhled plánku
- jazyk
- úvodní obrazovka

Tlačítka pro přidání lokomotivy a programování dekodéru jsou nad seznamem lokomotiv.

Velikost části pod plánkem změníte tažením za mezeru nad ní nebo vedle ní. Stejně změníte šířku
formulářů vedle plánku. Obvyklou velikost vrátí dvojklik na mezeru. Hradlo si velikosti pamatuje.

Řádek dole ukazuje poslední hlášení. Kliknutím na něj otevřete všechna hlášení vedle ovladačů. Dokud
má vlak poruchu, jeho jméno v tomto řádku zůstává.

Záhlaví ukazuje název a adresu centrály. V úpravě plánu můžete zadat jiný název.

## Přiblížení a panely

Plánek přiblížíte jedním z těchto způsobů:

- kolečkem myši
- dvěma prsty
- tlačítky v rohu plánku
- klávesami `+` a `-`

Celý plánek ukáže klávesa `0`. Přiblížený plánek posunete tažením.

Velké kolejiště může mít panely. Jsou to záložky nad plánkem, které ukazují části kolejiště,
například jednu stanici. Takhle přidáte panel:

1. Přibližte plánek na danou část.
2. Klikněte na „+ Panel“.
3. Zadejte název.

Přes „Upravit panel“ můžete změnit název, uložit viditelnou část nebo panel smazat. Celý panel znovu
ukáže klávesa `0`. Panely mění jen pohled. Jízdní cesta může vést z jednoho panelu do druhého. Každá
otevřená stránka může ukazovat jiný panel, například v telefonu.

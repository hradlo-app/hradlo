# Plán kolejiště

Koleje, výhybky, návěstidla, texty a lokomotivy upravujete přímo v aplikaci. Úpravu plánu otevřete
přes tři tečky („Více“) a „Upravit plán“.

![Úprava plánu s vybranou výhybkou a jejími vlastnostmi](../../images/cs/editor.webp)

Když se jedna výhybka přestavuje na špatnou stranu, vyberte ji v úpravě plánu. Potom zaškrtněte
„Obráceně zapojená“. U návěstidla je v úpravě plánu tabulka povelů. Tyto povely posílá Hradlo beze
změny.

## Koleje a výhybky v úpravě plánu

Takhle nakreslíte kolej:

1. Klikněte na „+ Kolej“.
2. Klikejte do plánku bod po bodu.
3. Kolej dokončíte dvojklikem na její poslední bod.
4. Klikněte na první bod další koleje, nebo kreslení ukončete klávesou `Esc`.

Konec koleje se chytí nejbližší větve výhybky nebo konce jiné koleje. Místo ukáže kroužek. S klávesou
`Alt` se kolej nepřichytává. Skoro vodorovnou nebo svislou kolej Hradlo samo narovná.

Staniční kolej se šikmými konci nakreslíte jako jednu kolej:

1. Klikněte na větev první výhybky.
2. Klikněte na oba rohy koleje. Hradlo je srovná do směru větví.
3. Dvojklikněte na větev druhé výhybky.

Když konec koleje leží uprostřed jiné koleje, Hradlo tam výhybku přidá samo. Ručně výhybku přidáte
tak, že kliknete na „+ Výhybka“ a potom do plánku. Ke každé větvi výhybky dotáhněte
kolej. Větev bez koleje označí žlutý kroužek. Výhybku s takovou větví Hradlo nemůže použít. Dvě
výhybky můžete dát i přímo k sobě. Když se jejich větve dotýkají, Hradlo je spojí.

Nová výhybka rozdělí kolej pod sebou na dvě části. Obě části si nechají číslo snímače. Když má každá
část vlastní snímač, zadejte druhé číslo. Délku v cm Hradlo rozdělí podle kresby. Když znáte skutečné
délky, opravte je.

Takhle nakreslíte spojku mezi dvěma rovnoběžnými kolejemi:

1. Nakreslete koleje 4 body mřížky od sebe.
2. Klikněte na „+ Výhybka“ a potom na první kolej.
3. Klikněte na „+ Výhybka“ a potom na druhou kolej, o 2 body vedle.
4. Obě výhybky otáčejte klávesou `R`, dokud se jejich odbočky nedotknou.
5. Když se obě výhybky přestavují najednou, zadejte jim stejnou adresu a klikněte na „Spojit je“.

Pro křižovatkovou spojku přidejte další dvě výhybky v opačném směru. Seznam výhybek takové výhybky
ukazuje jako jednu, s jednou ikonou. Když má každá výhybka svůj povel, nechte jim různé adresy.

Některé výhybky nemají přestavník a jazyky jim přehodí vlak jedoucí po hrotu. Takovou výhybku vyberte a
zaškrtněte „Bez přestavníku, přehodí ji vlak jedoucí po hrotu“. Hradlo jí pak neposílá povely. Cestu přes
ni postaví jen po hrotu, proti hrotu nikdy.

Koleje se můžou křížit. Tyto věci úprava plánu odmítne a napíše důvod:

- kolej napříč přes výhybku
- kolej po jiné koleji
- křivou kolej mezi dvěma pevnými konci
- dvě výhybky na stejném místě
- návěstidlo na výhybce

Když něco na takové místo přesunete, Hradlo to vrátí zpátky.

## Přesunutí části plánu

Najednou můžete přesunout i víc věcí, například celou stanici:

1. Klikněte na tlačítko s rohy čtverce vedle „Vybrat a posunout“.
2. Tažením nakreslete obdélník přes stanici.
3. Přetáhněte jednu z vybraných věcí na nové místo.

Obdélník můžete nakreslit i tažením s klávesou `Shift`. Jednu věc k výběru přidáte nebo z něj uberete
kliknutím s klávesou `Shift`. Klávesa `Delete` výběr smaže.

Koleje, které vedou z výběru ven, zůstanou připojené. Hradlo je natáhne, nebo na nich udělá ohyb. Když
na ohyb není místo, Hradlo výběr vrátí zpátky. Vyberte pak větší část, nebo ji přesuňte jinam. Jízdní
cesty a jízdní řády se nezmění.

Když umístíte návěstidlo blízko koleje, Hradlo ho posune přesně na ni. Stejně to funguje, když
návěstidlo nebo výhybku táhnete. S klávesou `Alt` se nepřichytí.

Vybranou výhybku, návěstidlo nebo kolej otočíte klávesou `R`. Návěstidlo pak platí pro opačný směr.
Kolej se otočí o 90 stupňů.

Plán můžete nejdřív nakreslit a čísla snímačů zadat později. V úpravě plánu Hradlo zvýrazní každou
kolej, která nemá číslo snímače.

Úprava plánu neukazuje, které koleje jsou obsazené. Když chcete ověřit číslo snímače, vyberte kolej.
Pod číslem Hradlo ukáže, jestli je obsazená, nebo volná.

Výhybka převezme snímač koleje, na které leží, i když jeho číslo zadáte později. Když je tento snímač
obsazený, Hradlo se před přestavením výhybky zeptá. Koleje můžete změnit ve formuláři výhybky:
křížkem kolej odeberete, tlačítkem „Kolej“ se znaménkem plus a kliknutím v plánku ji přidáte.

## Kontrola plánu

Hradlo najde chyby, které brání jízdě vlaků. Jejich počet je na tlačítku „Kontrola plánu“. Takhle
chyby opravíte:

1. V úpravě plánu klikněte na „Kontrola plánu“.
2. Klikněte na chybu. Hradlo ukáže její místo v plánku.
3. Když je pod chybou tlačítko, klikněte na něj. Například „Přidat výhybku“ výhybku přidá.
4. Když tam tlačítko není, opravte plán ručně.

Chyba je například kolej bez čísla snímače nebo špatně natočená výhybka. Když má kolej volný konec,
klikněte na „Je to kusá kolej“ nebo konec připojte.

Výhybka nesmí mít snímač úseku, na kterém před ní čekají vlaky. Hradlo ji tam nepřestaví, dokud konec
vlaku zasahuje do předchozího úseku. Takový vlak by čekal navždy. Kontrola proto takovou výhybku
ukáže. Opravte ji jedním z těchto způsobů:

- Když výhybka patří k dalšímu úseku, vyberte u ní jeho kolej.
- Když snímač odpovídá kolejišti, nastavte u návěstidla „Na Stůj zastavit po“. Zadejte tolik sekund,
  aby vlak vjel do úseku celý a zastavil před výhybkou.

## Měřítko kolejiště

Měřítko Hradlo používá pro rychlosti v km/h a pro skutečné délky ve „Statistiky“. Takhle ho nastavíte:

1. V úpravě plánu klikněte na prázdné místo plánku.
2. Vyberte „Měřítko kolejiště“.
3. Klikněte na „Uložit plán“.

Vybrat ho můžete i ve „Statistiky“ a po měření rychlosti. Je to pořád stejná hodnota.

## Zpětná vazba výhybek

Některé výhybky mají kontakty, které hlásí polohu jazyků. Připojte je na volné vstupy detektoru.
Hradlo pak ví, jestli se výhybka opravdu přestavila. Takhle zpětnou vazbu nastavíte:

1. V úpravě plánu vyberte výhybku.
2. V poli „Zpětná vazba“ zvolte „Jeden snímač“ nebo „Dva snímače“.
3. Zadejte čísla snímačů. Stejné číslo nesmí mít žádný úsek.
4. U jednoho snímače zvolte polohu, ve které je kontakt sepnutý.
5. Uložte plán.

Jeden snímač je v jedné poloze sepnutý a v druhé rozepnutý. Dva snímače poznají i výhybku, která
zůstala mezi polohami. Když mají dvě výhybky stejnou adresu, použijte dva snímače. Jeden snímač
nepozná, že se přestavila jen jedna z nich.

Se zpětnou vazbou Hradlo dělá tohle:

- Plánek ukazuje skutečnou polohu, i po spuštění a po přestavení rukou.
- Návěstidlo povolí jízdu, až kontakty potvrdí všechny výhybky v cestě.
- Když potvrzení do 3 s nepřijde, Hradlo povel zopakuje. Udělá to jednou a jen tehdy, když na výhybce
  není vlak.
- Když se výhybka ani potom nepřestaví, zoranžoví a návěstidlo zůstane na Stůj.
- Když výhybka v postavené cestě ztratí polohu na 1 s, návěstidlo přejde na Stůj.

Můžete to vyzkoušet v simulátoru. V ukázce mají zpětnou vazbu výhybky 5, 13 a 14. Na záložce
„Výhybky“ klikněte na „Porucha“. Výhybka pak zůstane, kde je. Opravíte ji dalším kliknutím na
„Porucha“.

## Výhybky, snímače, návěstidla a osvětlení

Záložky vedle seznamu lokomotiv ukazují všechny výhybky, snímače, návěstidla a světla. V každém
řádku je stav a tlačítka. Výhybku, snímač nebo návěstidlo otevřete v úpravě plánu tlačítkem
„Upravit“ nebo dvojklikem na řádek. U snímače řádek ukazuje i počet změn a krátkých výpadků od
spuštění.

U výhybky ikona ukazuje polohu jako na plánku. Mezera je u větve, na kterou výhybka není přestavená.
Zelená ikona znamená výhybku zamčenou jízdní cestou, oranžová výhybku, která se nepřestavila.

Když snímač ztrácí kontakt, nastavte jeho úseku v úpravě plánu zpoždění. Volba se jmenuje „Uvolnění
brát po“. Nejvíc je 60 s. Úsek pak zůstane obsazený, dokud snímač tak dlouho nehlásí volno. Zpoždění
do 4 s vlaky nezdrží, protože cesta před uvolněním vždy čeká 4 s.

Záložka „Snímače“ počítá i výpadky, které zpoždění skryje. Zpoždění pro „obsazeno“ neexistuje,
protože vlaky by pak zastavovaly pozdě.

## Osvětlení

Záložka „Osvětlení“ ukazuje světla kolejiště, například pouliční lampy. Světlo přidáte tlačítkem
„+“. Zadejte název a adresu výstupu na modulu příslušenství. Světla a výhybky používají stejný
rozsah adres. Dokud centrála nenahlásí jiný stav, Hradlo ukazuje poslední známý. Po spuštění
neposílá Hradlo světlu žádný povel.

Když zaškrtnete „Podle modelového času“, zadejte čas rozsvícení a čas zhasnutí. Zadejte například
18:00 a 6:00. Po spuštění pak Hradlo nastaví světlo podle aktuálního [modelového
času](automatic-operation.md#odjezdy-podle-hodin). Když světlo rozsvítíte nebo zhasnete ručně,
zůstane tak do svého dalšího času.

![Záložka Osvětlení](../../images/cs/lights.webp)

### Přepínače

Přepínač má dva stavy, například napájení koleje z jedné nebo druhé strany. Takhle ho přidáte:

1. Na záložce „Osvětlení“ klikněte na „+“.
2. Vyberte „Přepínač se dvěma stavy“.
3. Zadejte adresu a název každého stavu.
4. V „Nepřepínat, když jsou obsazené koleje“ přidejte koleje.

Když je některá z těchto kolejí obsazená nebo přes ni vede cesta, Hradlo nepřepne. Na rozdíl od výhybky
tento povel nejde ani potvrdit.

## Nástupiště, mosty a přejezdy

Nástupiště, mosty a lávky jsou jen kresba. Na jízdu vlaků nemají vliv. Takhle je přidáte:

1. V úpravě plánu klikněte na „+ Nástupiště“. Potom klikněte v plánku na jeho místo.
2. Přetáhněte konce čáry na správná místa.
3. Čáru otočíte klávesou `R`.

Přejezd přidáte tlačítkem „+ Přejezd“ a kliknutím na kolej. Konce silnice přetáhněte na správná
místa. I přejezd je jen kresba. Hradlo závory neovládá a neukazuje, jestli jsou zavřené.
Vzhled „Reléový pult (ČSD)“ přejezdy na panelu neukazuje.

## Směr jízdy na trati

Šipka vedle trati ukazuje směr jízdní cesty, která je tam postavená. Platí pro celou trať mezi
nejbližšími výhybkami. Uvidíte tak i vlak, který vyjíždí z druhé stanice. Bez jízdní cesty ukazuje
šipka na obě strany. Když má trať [souhlas](train-routes.md#traťový-souhlas), ukazuje šedá šipka
otevřený směr. Takhle ji přidáte:

1. V úpravě plánu klikněte na „+ Šipka“. Potom klikněte na trať u vjezdového návěstidla.
2. Na druhou stranu koleje šipku přesunete klávesou `R`.

Vzhled „Reléový pult (ČSD)“ šipky na panelu neukazuje.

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
a po ztrátě spojení nezná Hradlo polohu mostu až do prvního povelu. U točny v DCC-EX je to jinak.

DCC-EX může řídit točnu samo, například EX-Turntable. Hradlo pak ukazuje polohu a pohyb, které
DCC-EX hlásí. Takhle to nastavíte:

1. Na úvodní obrazovce vyberte jako centrálu DCC-EX.
2. Ve vlastnostech točny vyplňte „Číslo točny v DCC-EX“.
3. Ke každé koleji zadejte její polohu v DCC-EX, od 1 do 48.
4. Podle potřeby zadejte jinou polohu pro druhý konec mostu.

Když DCC-EX neohlásí konec pohybu do doby „Nejdelší doba otáčení“, Hradlo vás na to upozorní.
Poloha mostu je pak neznámá. DCC-EX umí použít i točnu s obyčejným dekodérem příslušenství. Tento
dekodér pohyb nehlásí, Hradlo proto čeká celou „Nejdelší dobu otáčení“.

Když vlak stojí přes okraj mostu, může při pohybu mostu vykolejit. V těchto případech se proto
Hradlo nejdřív zeptá:

- Most i kolej u mostu jsou obsazené.
- Kolej u mostu je obsazená a most nemá snímač.
- Hradlo nezná polohu mostu a žádný snímač nehlásí, že je most volný.

Jízdní cesty a automatické vlaky končí na poslední koleji před točnou. Na most vjíždějte ručně.

## Uspořádání panelu

Tyto funkce jsou v záhlaví pod třemi tečkami („Více“):

- úprava plánu
- odjezdová tabule
- vzhled plánku
- jazyk
- úvodní obrazovka

Tlačítka pro přidání lokomotivy a programování dekodéru jsou nad seznamem lokomotiv.

Velikost části pod plánkem změníte tažením za mezeru nad ní nebo vedle ní. Stejně změníte šířku
formulářů vedle plánku. Obvyklou velikost vrátí dvojklik na mezeru. Hradlo si velikosti pamatuje.

V malém okně nebo na malé obrazovce jsou všechny záložky v jedné řadě. Hradlo pak pod plánkem ukazuje
jen vybranou část. Šipka na konci řady tuto část skryje a plánek se zvětší. Znovu ji ukáže kliknutí
na šipku nebo na záložku. Šipku má i větší dotyková obrazovka.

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

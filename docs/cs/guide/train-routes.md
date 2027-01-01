# Jízdní cesty

Takhle postavíte jízdní cestu:

1. Klikněte na kolej, na které vlak stojí, nebo na návěstidlo před vlakem.
2. Klikněte na jednu ze zvýrazněných kolejí.
3. Když se Hradlo zeptá na směr, vyberte ho.

Hradlo přestaví výhybky, zamkne cestu a povolí jízdu na návěstidle. Za vlakem uvolňuje cestu úsek po
úseku. Úsek je volný až po 4 s bez vlaku, protože vlaky na krátké chvíle ztrácejí kontakt.

![Vybraná kolej, na které stojí vlak, a zvýrazněné koleje, na které jde postavit cestu](../../images/cs/route.webp)

Když je cílová kolej obsazená, Hradlo se nejdřív zeptá. Cestu pak postaví, ale návěstidlo zůstane na
stůj. Až se kolej uvolní, návěstidlo samo povolí jízdu.

Na obsazenou kolej pustíte vlak přivolávací návěstí. Návěstidlo pro ni musí mít povel.

1. Klikněte na návěstidlo na začátku postavené cesty.
2. Klikněte na „Přivolávací návěst“.
3. Povel potvrďte.

Vlak pak jede podle rozhledu. Vlak, který řídíte ručně, Hradlo před stojícími vozidly nezastaví.

Dokud je cesta postavená, jsou červené jen koleje, po kterých vlak jede. Bez cesty je červený celý
obsazený úsek.

### Čekající cesty

Když Hradlo nemůže cestu postavit hned, napíše důvod. Tlačítkem „Zařadit do fronty“ ji necháte
čekat. Hradlo ji postaví, jakmile to půjde. Čekající cesty a jejich důvody ukazuje pruh nad plánkem.
Cestu z fronty odeberete křížkem vedle ní.

Čekající cesty nemají přednost před automatickými vlaky. „Stop všech vlaků“ frontu vyprázdní. Hradlo
ji vyprázdní i při vypnutí napájení nebo ztrátě spojení.

## Tabulka jízdních cest

Všechny možné cesty najde Hradlo v plánu, nemusíte je zadávat. V tabulce je vidíte a můžete zakázat
ty, které nechcete:

1. Klikněte na tři tečky („Více“) a pak na „Upravit plán“.
2. Klikněte na „Jízdní cesty“.
3. Klikněte na název cíle. Hradlo ukáže cestu na plánku.
4. Zrušte zaškrtnutí u cesty, která se nemá používat.
5. Klikněte na „Uložit plán“.

Zakázanou cestu Hradlo nepostaví, ani automatickým vlakům. Tabulka ukazuje i cesty přes
právě nakreslené koleje. Plán uložíte, jen když není postavená žádná cesta a žádný vlak není v automatickém provozu.

Když chcete schválit každou cestu, zaškrtněte „Používat jen schválené cesty“. Cesta, která přibude po
změně plánu, pak čeká na vaše schválení. Upozorní na ni „Kontrola plánu“.

![Tabulka jízdních cest. Vybraná cesta má dvě podmínky: výhybku a kolej](../../images/cs/routes.webp)

### Podmínky cesty

Cesta může potřebovat víc než své koleje a výhybky. Podmínku přidáte takhle:

1. Klikněte v tabulce na cíl cesty. Cesta i její podmínky se ukážou v plánku.
2. Klikněte na „Výhybka nebo kolej“ se znaménkem plus.
3. Klikněte v plánku na výhybku nebo kolej, nebo ji vyberte ze seznamu.
4. Vyberte stav, který cesta potřebuje.

Podmínku odeberete křížkem vedle ní. Stavy jsou tyhle:

- **Přímo** nebo **Odbočkou** u výhybky: Hradlo přestaví i tuhle výhybku a zamkne ji s cestou.
  Hodí se pro odvratnou výhybku vedle cesty, přes kterou by mohl z boku přijet jiný vlak.
- **Volná** u koleje: cesta jde postavit, jen když je tahle kolej volná. Dokud se cesta neuvolní, žádná
  jiná tam nevede. Když se kolej obsadí dřív, než vlak vyjede, návěstidlo se vrátí na stůj.
- **Obsazená** u koleje: cesta jde postavit, jen když na téhle koleji stojí vlak.

Když je v plánu trať se souhlasem, můžete zaškrtnout i „Trať musí mít souhlas už předem“. Cesta pak jde
postavit, jen když je trať už otevřená pro její směr. Bez téhle podmínky cesta trať otočí sama. Popisuje
to [Traťový souhlas](#traťový-souhlas).

## Štítky a výluky

Ke koleji nebo k výhybce můžete připnout štítek:

1. Klikněte na kolej nebo výhybku v plánku pravým tlačítkem.
2. Napište text.
3. Kolej vyloučíte zaškrtnutím „Výluka, nepovede sem žádná jízdní cesta“.
4. Klikněte na „Uložit“.

Když kolej nejdřív vyberete, můžete kliknout i na „Štítek…“ v liště.

Ve vzhledu JOP má kolej se štítkem tyrkysové pozadí a vyloučená kolej hnědé. Ostatní vzhledy ukazují štítek
žlutou visačkou a výluku žlutým křížem. V IECC má vyloučená kolej místo kříže modrý okraj. Když cesta vede přes kolej se štítkem, Hradlo
štítek ukáže a nejdřív se zeptá. Na vyloučenou kolej žádná cesta nevede, ani automatickým vlakům. Vlak,
který tam stojí, může odjet.

Uzavřená výhybka zůstane ve své poloze a nikdo ji nepřestaví. Hradlo pak staví jen cesty, které tuto
polohu potřebují. Štítky a výluky zůstanou i po zavření programu. Odstraníte je tak, že je znovu
otevřete a kliknete na „Odstranit“.

## Traťový souhlas

Jednokolejná trať může mít traťový souhlas. Je pak otevřená jen pro jeden směr. Vlak může ze stanice
odjet jen tímto směrem.

1. V úpravě plánu klikněte na „+ Šipka“. Potom klikněte na trať u vjezdového návěstidla.
2. Vyberte šipku a zaškrtněte „Trať má traťový souhlas“.

Když postavíte cestu pro opačný směr, Hradlo trať otočí. Celá trať přitom musí být volná. Bez cesty
trať otočíte kliknutím na šipku.

Když je trať volná, je šipka šedá. Když je na trati cesta nebo vlak, je modrá. Vedle šipky uvidíte
automatický vlak, který na trati jede. Má-li odjezd podle hodin, je tam i jeho čas. Když vlak odjede
pozdě, plánovaný čas je šedý a skutečný žlutý.

Trať s [automatickým blokem](#automatický-blok) pro oba směry má souhlas i bez šipky.

## Posun

Posunem se vlak dostane na jinou kolej stejné stanice. Kolejiště přitom neobjíždí.

1. Klikněte na kolej, na které vlak stojí, nebo na návěstidlo před vlakem.
2. Klikněte na „Posun“.
3. Klikněte na zvýrazněný úsek za výhybkami.
4. Dojeďte vlakem do tohoto úseku, až bude celý za výhybkami.
5. Změňte směr vlaku.
6. Postavte jízdní cestu na novou kolej.

Návěstidlo ukáže „posun dovolen“. Volný musí být i úsek za zvýrazněným úsekem, protože vlak může
zastavit pozdě. Tlačítko „Posun“ se ukáže jen tam, odkud je posun možný.

„Poslat…“ udělá všechny tyto kroky samo. Popisuje to
[Automatický provoz](automatic-operation.md#poslání-vlaku-na-kolej).

Při „Poslat…“ vlak nejdřív jede dál, dokud není celý úsek s výhybkami volný. V automatickém provozu si
Hradlo zapisuje, jak dlouho každá lokomotiva úsekem projíždí. Po dvou průjezdech úsekem staniční
rychlostí vlak zastaví hned, jak je za výhybkami. Jeden posun tam a zpět jsou dva takové průjezdy. Je
to odhad s rezervou. Když je lokomotiva mnohem pomalejší než obvykle, před posunem jí vyčistěte kola.

## Vlaky bez návěstidel

Vlaky jezdí i bez návěstidel. Když v plánu žádná nejsou, používá Hradlo jen snímače. Vlak může
zastavit na každé koleji, která má snímač. V krátkém úseku s výhybkami nezastaví.

„Poslat…“, jízdní řády i ručně stavěné cesty fungují bez návěstidel.

Když do takového plánu přidáte návěstidla, vlaky mohou dál zastavit i na koleji bez návěstidla. Můžete
to změnit, aby cesty začínaly a končily jen u návěstidel:

1. Nakreslete návěstidla u všech kolejí, kde vlaky zastavují.
2. V úpravě plánu nic nevybírejte.
3. Odškrtněte „Vlaky smí zastavit i na koleji bez návěstidla“.

V ukázce a v plánech s návěstidly z verze 0.2.24 a starších je tato volba vypnutá.

## Návěsti

Návěstidlo na začátku cesty samo ukáže správnou návěst. V soustavě ČSD a SŽ je to:

| Následující návěstidlo | Přímo | Přes výhybku odbočkou |
|---|---|---|
| povoluje jízdu | volno | rychlost 40 a volno |
| povoluje 40 km/h | očekávej 40 | rychlost 40 a očekávej 40 |
| ukazuje stůj nebo kolej končí | výstraha | rychlost 40 a výstraha |

V úpravě plánu má každá výhybka volbu „Rychlost odbočkou, pro návěstidla“. Můžete nastavit 30 až 160 km/h.
Návěstidlo ukáže nejnižší rychlost z výhybek, které cesta projíždí odbočkou. Návěstidlo před ním pak
tuto rychlost předvěstí, například očekávej 80. Tato volba mění jen návěsti. Rychlost vlaků nemění.

Návěst závisí na dalším návěstidle. Změní se, když za ním postavíte cestu nebo když ho mine vlak.
Cesty od posunových návěstidel a cesty na manipulační koleje (čárkované) ukazují „posun dovolen“.
Když vlak vjede do cesty, návěstidlo se vrátí na stůj.

Návěst a žárovky návěstidla uvidíte po kliknutí na návěstidlo. Bez postavené cesty můžete návěst
nastavit i ručně, například na zkoušku skutečného návěstidla. Seznam ukazuje všechny návěsti. Návěst
bez povelu nemůžete vybrat. Tyto návěsti nastavíte jen ručně, Hradlo je samo nikdy nezvolí:

- přivolávací návěst
- jízda podle rozhledových poměrů
- jízda vlaku dovolena

V úpravě plánu má každé návěstidlo tabulku s povelem pro každou návěst. Povel je adresa a poloha.
Tabulka obsahuje jen rychlosti,
které mají výhybky v plánu. Vyplňte jen návěsti, které návěstidlo umí. Když návěst nemá povel, návěstidlo ukáže nejbližší
přísnější návěst. Jednoduché návěstidlo s červenou a zelenou ukáže zelenou. Návěstidlo bez adres se
mění jen v plánku a umí všechny návěsti.

Když je další návěstidlo blíž než na zábrzdnou vzdálenost, zaškrtněte „Další návěstidlo je blíž než na
zábrzdnou vzdálenost“. Návěstidlo pak předvěstění opakuje, například návěstí opakovaná výstraha.
Návěstidlo před ním ukazuje výstrahu už předem.

### Automatický blok

Dlouhou trať můžou návěstidla rozdělit na oddíly. Vlaky pak můžou jet za sebou. Na skutečné železnici
taková návěstidla pracují sama. Návěstidlo autobloku nastavíte takhle:

1. V úpravě plánu vyberte návěstidlo na konci úseku.
2. V poli „Druh“ vyberte „Oddílové návěstidlo autobloku“.

Když je další úsek volný, návěstidlo samo povolí jízdu, i bez vlaku. Když je úsek obsazený, ukazuje stůj.
Vždy také předvěstí další návěstidlo. Stůj ukazuje i tehdy, když před ním Hradlo drží vlak.
Návěstidlo, které dáte na stůj ručně, čeká na tlačítko „Vrátit autobloku“. Vlaky v automatickém provozu
dál jezdí jen po zamčených cestách. Když za návěstidlem následuje výhybka, povolí jízdu jen pro
postavenou cestu.

Na obrázku má návěstidlo bílý stožár, jak uvádí předpis D1 v článku 728. Činnost těchto návěstidel
popisuje článek 2424.

Trať může mít taková návěstidla pro oba směry. Otevřená je pak jen pro jeden směr a návěstidla druhého
směru ukazují stůj. Je to traťový souhlas z článku 2429. Když postavíte cestu pro druhý směr, Hradlo směr
trati otočí. Celá trať přitom musí být volná. Bez cesty směr otočíte takhle:

1. Klikněte na návěstidlo zavřeného směru.
2. Klikněte na „Otočit směr trati“.

Otevřený směr ukazuje šipka vedle trati. Když nakreslíte návěstidla pro oba směry, nepůjde ze stanice
ručně posunovat na tuto trať. „Poslat…“ to umí dál s lokomotivou, která úsekem už dvakrát projela.

### Dekodéry s více adresami

Některé dekodéry skládají návěst z poloh 2 až 5 adres, například ARD-SCOM-MX. Takové návěstidlo nastavte
takhle:

1. V úpravě plánu vyberte návěstidlo.
2. Zaškrtněte „Dekodér skládá návěst z několika adres“.
3. Vyplňte adresy, například `200-202` nebo `200, 202, 204`. První je nejnižší adresa.
4. U každé návěsti vyberte kombinaci podle tabulky dekodéru.

Každá kombinace má číslo a polohy svých adres. Znak + je přímo, − je odbočkou. První adresa má v čísle
hodnotu 1, další 2, 4, 8 a 16.

Když návěstidlo ukazuje špatné návěsti, dekodér může mít polohy obráceně. Pak klikněte na „Prohodit + a −“.

Hradlo pošle povely pro všechny adresy hned po sobě. Dekodér nastavte tak, aby na všechny počkal a teprve
potom návěst změnil. Předvěst má stejné nastavení.

## Předvěsti

Předvěst ukazuje předem návěst dalšího hlavního návěstidla na koleji. Vlaky u ní nezastavují. Takhle ji
přidáte:

1. V úpravě plánu klikněte na „+ Předvěst“. Potom klikněte na kolej před hlavním návěstidlem.
2. Když předvěst platí pro jízdu doleva, stiskněte klávesu `R`.
3. Když je to druhá předvěst blízko hlavního návěstidla, zaškrtněte „Opakovací“.
4. Když má předvěst dekodér, vyplňte povely pro její návěsti.

Když tabulku necháte prázdnou, předvěst se mění jen v plánku. Mezi předvěstí a jejím hlavním návěstidlem
nesmí být výhybka, na které se kolej větví. Předvěst bez hlavního návěstidla ukáže kontrola plánu.

Odjezdové návěstidlo předchozí stanice nevaruje před hlavním návěstidlem, které má předvěst. Když
předvěst nechcete kreslit, zaškrtněte u hlavního návěstidla „Má předvěst“.

Když má návěstidlo povel pro rychlost 60, očekávej 60 nebo přivolávací návěst, verze 0.2.11 a starší
plán neotevřou.

Verze 0.2.30 a starší plán neotevřou, když má návěstidlo povel pro některou z těchto návěstí:

- jiná rychlost než 40 a 60
- opakovaná návěst
- jízda podle rozhledových poměrů nebo jízda vlaku dovolena

Tyto verze neotevřou ani plán, ve kterém má návěst více adres. Návěstní soustavu neberou v úvahu.

## Návěstní soustavy

Nový plán má návěstní soustavu „ČSD, SŽ a ŽSR, od roku 1962“. Takhle ji změníte:

1. Otevřete úpravu plánu.
2. Nic nevybírejte.
3. V seznamu „Návěstní soustava“ vyberte soustavu.
4. Vyberte postupně každé návěstidlo a vyplňte povely pro jeho návěsti.

Seznam obsahuje tyto soustavy:

| Soustava | Rychlosti u návěstidla | Co předvěstí |
|---|---|---|
| ČSD, SŽ a ŽSR, od roku 1962 | 30 až 160 km/h | stůj a 40 až 160 km/h |
| ČSD, 1954 až 1962 | 40, 60 a 80 km/h | stůj a 40, 60 nebo 80 km/h |
| ČSD a SŽ, mechanická návěstidla | 40 km/h | stůj |
| DB, návěstidla H/V | 30 až 160 km/h | stůj a 30 až 160 km/h |
| DB, návěstidla Ks | 30 až 160 km/h | stůj a 30 až 160 km/h |
| DR, návěstidla Hl | 40, 60 a 100 km/h | stůj, společně 40 nebo 60 km/h, 100 km/h |
| ÖBB | 30 až 160 km/h | stůj a 30 až 160 km/h |
| PKP | 40, 60 a 100 km/h | stůj, společně 40 nebo 60 km/h, 100 km/h |

Místo rychlosti, kterou soustava nemá, Hradlo použije její nejbližší nižší rychlost. Rychlost nižší než 40 se
ukáže jako 40, když ji soustava nemá.

Změna na plánu nic neposune. Koleje, cesty a jízdní řády zůstanou stejné. Povely pro návěsti, které mají obě
soustavy, Hradlo zachová. Zachová i ostatní povely, ale nepoužívá je. Když se vrátíte k první soustavě,
najdete je tam znovu.

Tabulka návěstidla obsahuje vždy návěsti zvolené soustavy. Dekodér nastavte na stejnou soustavu. Potom
vyplňte adresu a polohu, kterou má dekodér pro každou návěst.

Tabulka uvádí u návěsti i její označení z předpisu, například Hl 10, Ks 2, Vr 0 nebo S5.

Přivolávací návěst a jízdu podle rozhledových poměrů nastavíte jen ručně. Jízdu podle rozhledových poměrů nemají
všechny soustavy.

Opakované návěsti mají jen světelná návěstidla ČSD, SŽ a ŽSR. V ostatních soustavách také zaškrtněte „Další
návěstidlo je blíž než na zábrzdnou vzdálenost“. Návěstidlo před ním pak předvěstí také.

### Hlavní návěstidlo a předvěst na jednom stožáru

V soustavách H/V a ÖBB jsou hlavní návěstidlo a předvěst oddělené, i když stojí na jednom stožáru. Každé má vlastní
povely:

1. Vyberte hlavní návěstidlo.
2. Vyplňte povely pro jeho návěsti. Ty říkají jen rychlost u tohoto návěstidla.
3. Zaškrtněte „Má na stožáru předvěst dalšího návěstidla“.
4. Do druhé tabulky vyplňte povely pro předvěst.

Když hlavní návěstidlo ukazuje stůj, předvěst na jeho stožáru je zhasnutá. Hradlo pro to neposílá žádný povel.
Nastavte tak dekodér.

Hlavní návěstidlo bez této předvěsti další návěstidlo nepředvěstí. Pak nakreslete předvěst před další hlavní
návěstidlo.

### Návěsti soustav Hl a PKP

Řádek je rychlost u návěstidla, sloupec je rychlost u dalšího návěstidla. První označení platí pro Hl, druhé pro
PKP:

| Rychlost | Plná rychlost | 100 km/h | 40 nebo 60 km/h | Stůj |
|---|---|---|---|---|
| Plná rychlost | Hl 1, S2 | Hl 4, S3 | Hl 7, S4 | Hl 10, S5 |
| 100 km/h | Hl 2, S6 | Hl 5, S7 | Hl 8, S8 | Hl 11, S9 |
| 60 km/h | Hl 3b, S10a | Hl 6b, S11a | Hl 9b, S12a | Hl 12b, S13a |
| 40 km/h | Hl 3a, S10 | Hl 6a, S11 | Hl 9a, S12 | Hl 12a, S13 |

### Starší návěstidla ČSD

Mechanická návěstidla ukazují rychlost 40 dvěma rameny. Žluté rameno varuje před návěstidlem na stůj. Návěst pro
posun nemají.

Světelná návěstidla z let 1954 až 1962 ukazují pro rychlost 40 dvě žlutá světla (vjezd odbočkou). Neříkají, co
ukazuje další návěstidlo. Dvě zelená světla (průjezd odbočkou) znamenají rychlost 60 nebo 80 a potom volno.

## Předpisy

Návěsti a jejich světla vycházejí z těchto předpisů:

- ČSD, SŽ a ŽSR od roku 1962 a mechanická návěstidla: [SŽDC D1](https://profesis.ckait.cz/wp-content/uploads/2020/07/szdc-d1.pdf), Dopravní a návěstní předpis ve znění změn č. 1 až 4 (2018)
- stejná soustava na Slovensku: [ŽSR Z 1](https://www.zsr.sk/dopravcovia/legislativa/legislativa/_/attachment/inline/41f0f5dd-77fd-4649-b179-d22c16539172:0e2a5bdc51350a66f4740f87107508528a561a77/zsr-z-1.pdf) (2011). Světla pro 40 až 100 km/h má stejná
- H/V, Ks a Hl: [Richtlinie 301](https://www.dbinfrago.com/resource/blob/13699534/f8aa2f00d7c281a066d7846bbeb1e41a/Ril-301-INB-2027-data.pdf) společnosti DB InfraGO, návěstní předpis. Moduly 301.0101 a 301.0201 (H/V), 301.0102 (Ks) a 301.0103 (Hl, převzatý z DV 301)
- ÖBB: [Eisenbahnbau- und -betriebsverordnung](https://www.ris.bka.gv.at/Dokumente/BgblAuth/BGBLA_2014_II_156/BGBLA_2014_II_156.pdf), příloha 5 (BGBl. II č. 156/2014)
- PKP: instrukce Ie-1 společnosti PKP PLK. Zdrojem byla [PKM-03](https://www.pkm-sa.pl/wp-content/uploads/2025/06/PKM-03-20250618.pdf) (2025), instrukce jiné železnice se stejnými návěstmi
- ČSD z let 1954 až 1962: předpis D1 z roku 1954. Zdrojem byl [popis jeho návěstidel](https://vlaky.bestsite.cz/zeleznice/vyvoj-navestidel-csd-cast-iii-1946-1962-2-17.htm), ne samotný předpis

Obrázky návěstidel vycházejí z vyobrazení v těchto předpisech. Ukazují pořadí světel, značení stožáru a rychlost
přerušování. Tuto rychlost uvádí jen český předpis. V ostatních soustavách světla blikají jeho pomalou rychlostí.

Hradlo je pro modelovou železnici. Tyto předpisy nenahrazuje.
Hradlo není spojené s žádnou železniční společností. Názvy drah slouží jen k označení návěstních soustav.

# Jízdní cesty

Takhle postavíte jízdní cestu:

1. Klikněte na návěstidlo.
2. Klikněte na jednu ze zvýrazněných kolejí.

Hradlo přestaví výhybky, zamkne cestu a povolí jízdu na návěstidle. Za vlakem uvolňuje cestu úsek po
úseku. Úsek je volný až po 4 s bez vlaku, protože vlaky na krátké chvíle ztrácejí kontakt.

![Vybrané návěstidlo a zvýrazněná kolej, na kterou jde postavit cestu](../../images/cs/route.webp)

## Posun

Posunem se vlak dostane na jinou kolej stejné stanice. Kolejiště přitom neobjíždí.

1. Klikněte na návěstidlo před vlakem.
2. Klikněte na „Posun“.
3. Klikněte na zvýrazněný úsek za výhybkami.
4. Dojeďte vlakem do tohoto úseku, až bude celý za výhybkami.
5. Změňte směr vlaku.
6. Postavte jízdní cestu od návěstidla před vlakem na novou kolej.

Návěstidlo ukáže „posun dovolen“. Volný musí být i úsek za zvýrazněným úsekem, protože vlak může
zastavit pozdě. Tlačítko „Posun“ se ukáže jen u návěstidel, od kterých je posun možný.

„Poslat…“ udělá všechny tyto kroky samo. Popisuje to
[Automatický provoz](automatic-operation.md#poslání-vlaku-na-kolej).

## Návěsti

Návěstidlo na začátku cesty samo ukáže správnou návěst české návěstní soustavy:

| Následující návěstidlo | Přímo | Přes výhybku odbočkou |
|---|---|---|
| povoluje jízdu | volno | rychlost 40 a volno |
| povoluje 40 km/h | očekávej 40 | rychlost 40 a očekávej 40 |
| ukazuje stůj nebo kolej končí | výstraha | rychlost 40 a výstraha |

V úpravě plánu má výhybka volbu „Odbočkou rychlostí 60“. Když ji mají všechny výhybky, které cesta
projíždí odbočkou, návěstidlo ukáže místo rychlosti 40 rychlost 60. Návěstidlo před ním pak ukáže
očekávej 60. Tato volba mění jen návěsti. Rychlost vlaků nemění.

Návěst závisí na dalším návěstidle. Změní se, když za ním postavíte cestu nebo když ho mine vlak.
Cesty od posunových návěstidel a cesty na manipulační koleje (čárkované) ukazují „posun dovolen“.
Když vlak vjede do cesty, návěstidlo se vrátí na stůj.

Návěst a žárovky návěstidla uvidíte po kliknutí na návěstidlo. Bez postavené cesty můžete návěst
nastavit i ručně, například na zkoušku skutečného návěstidla. Seznam ukazuje všechny návěsti. Návěst
bez povelu nemůžete vybrat. Přivolávací návěst můžete nastavit jen ručně. Žádná cesta ji nepoužívá.

V úpravě plánu má každé návěstidlo tabulku s povelem pro každou návěst. Povel je adresa a poloha.
Vyplňte jen návěsti, které návěstidlo umí. Když návěst nemá povel, návěstidlo ukáže nejbližší
přísnější návěst. Jednoduché návěstidlo s červenou a zelenou ukáže zelenou. Návěstidlo bez adres se
mění jen v plánku a umí všechny návěsti.

Volbu „Má předvěst“ použijte u vjezdového návěstidla za dlouhou tratí. Odjezdové návěstidlo
předchozí stanice pak před tímto vjezdovým návěstidlem nevaruje.

Když má návěstidlo povel pro rychlost 60, očekávej 60 nebo přivolávací návěst, verze 0.2.11 a starší
plán neotevřou.

# Pojistky

Vlaky, které řídíte z panelu, zastaví Hradlo v těchto případech:

- Okno ani žádná otevřená stránka 6 s neodpovídá. Odjezdová tabule se jako otevřená stránka
  nepočítá.
- Stránka, ze které řídíte vlak, 6 s neodpovídá. Hradlo pak zastaví jen tento vlak. Stane se to
  třeba tehdy, když se zařízení uspí.
- Spojení s centrálou se po ztrátě obnoví.
- Ukončíte Hradlo.
- Selže samotné Hradlo. Před koncem pak pošle všem vlakům povel k zastavení.

Platí také tyto pojistky:

- Když je úsek obsazený, jeho výhybka se přestaví, až když to potvrdíte. Otázka zůstane nad plánkem
  15 s. Zrušíte ji klávesou Esc nebo kliknutím do plánku. Hradlo tam ukazuje i odmítnuté povely.
- Když má výhybka [zpětnou vazbu](layout-plan.md#zpětná-vazba-výhybek), návěstidlo povolí jízdu, až
  kontakty potvrdí její polohu.
- Stop má přednost před všemi čekajícími povely. Ukončí také všechna [pravidla](rules.md).
- Spřažené lokomotivy zastaví společně. Platí to, i když centrála jednu z nich ztratí nebo ji
  zastaví jiný ovladač.
- Když vlak v automatickém provozu zmizí snímačům před koncem své cesty, zastaví. Hradlo pak napíše,
  který snímač máte zkontrolovat.
- Po spuštění se žádný vlak nerozjede sám. Nejdřív potvrďte uložené polohy. Potom pokračujte v
  automatickém provozu.
- Po připojení nastaví Hradlo návěstidla postupně na Stůj.
- Když centrála LocoNet 4 s mlčí, Hradlo jí pošle dotaz. Bez odpovědi se spojení asi po 12 s počítá
  za ztracené. Hradlo se pak připojí znovu.

![Otázka před přestavením výhybky v obsazeném úseku](../../images/cs/question.webp)

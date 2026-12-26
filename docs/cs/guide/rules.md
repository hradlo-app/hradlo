# Pravidla

Pravidlo určuje, co má kolejiště udělat samo. Například se rozsvítí světlo, když přijede vlak,
lokomotiva zahouká před tunelem nebo jedno tlačítko přestaví několik výhybek. Pravidlo založíte v
záložce „Pravidla“ tlačítkem „Přidat“. Má dvě části.

![Záložka Pravidla se dvěma pravidly](../../images/cs/rules.webp)

**Kdy** určuje, co pravidlo spustí:

- jen tlačítko „Spustit“ v seznamu
- vlak vjede do úseku nebo z něj odjede
- výhybka se přestaví do vybrané polohy
- [modelový čas](automatic-operation.md#odjezdy-podle-hodin)

Pravidlo pro úsek může platit jen pro jeden vlak. Hradlo pozná jen vlaky, které samo řídí. Když úsek
obsadí něco jiného, spustí se pravidla pro „kterýkoli“. Pravidla pro úseky a výhybky mohou platit
jen v části dne, například od 18:00 do 6:00.

**Potom** obsahuje kroky pravidla. Hradlo je dělá jeden po druhém:

- rozsvítí nebo zhasne světlo
- přestaví výhybku
- zapne nebo vypne funkci lokomotivy
- počká
- ukáže hlášení

Funkce může patřit vlaku, který pravidlo spustil.

![Pravidlo: když večer vjede vlak do stanice, rozsvítí se světlo a lokomotiva zahouká](../../images/cs/rule.webp)

Seznam ukazuje, která pravidla právě běží. „Vypnout“ pravidlo zachová, ale samo se pravidlo
nespustí. Jeho tlačítkem ho můžete spustit dál.

## Co pravidla nedělají

- Pravidlo nikdy nerozjede vlak.
- Výhybku přestaví pravidlo za stejných podmínek jako panel. Když by se panel zeptal, například v
  obsazeném úseku, pravidlo skončí s hlášením.
- Když výhybku přestaví pravidlo, jiné pravidlo se tím nespustí.
- „Stop všech vlaků“ a ztráta spojení ukončí všechna pravidla.

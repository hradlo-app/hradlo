# Snímače obsazení

Po připojení se Hradlo ptá detektorů LocoNetu na jejich stav, jednoho po druhém. Trvá to od dvou
sekund do několika desítek sekund. Do té doby je plánek šedý, protože Hradlo stav kolejiště nezná.
Hlášení nad plánkem ukazuje, kolik snímačů odpovědělo a které chybějí.

Hradlo se ptá znovu, dokud neodpoví všechny snímače plánu. Snímač, který neodpovídá, uvidíte v pruhu
nad plánkem a v hlášeních. Když stav úseku není známý, Hradlo ho bere jako obsazený. Žádná cesta tam
nevede a jeho výhybky se přestaví, až když to potvrdíte.

Některé detektory odpovídají jen za obsazené úseky. Všechny úseky ohlásí po zprávě, která zapíná
napájení kolejí. Udělají to, i když už je napájení zapnuté. Hradlo proto tuto zprávu pošle centrále
LocoNet hned po připojení.

Když po této zprávě žádný úsek nehlásí volno, Hradlo napájení kolejí na 3 s vypne a znovu zapne.
Udělá to jednou po každém připojení a jen za těchto podmínek:

- Nepohybuje se žádný známý vlak.
- Není postavená žádná cesta.
- Neběží automatický provoz.

Když je napájení vypnuté nebo po nouzovém zastavení, Hradlo napájení nezapne.

![Záložka Snímače se stavem všech úseků](../../images/cs/sensors.webp)

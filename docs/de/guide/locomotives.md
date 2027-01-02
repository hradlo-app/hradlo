# Loks und Wagen

## Eine Lok hinzufügen

1. Klicken Sie über der Liste der Loks auf „+“.
2. Geben Sie den Namen und die DCC-Adresse ein.
3. Klicken Sie auf „Speichern“.

Kennen Sie die Adresse nicht, lassen Sie sie von Hradlo auslesen:

1. Halten Sie alle Züge an.
2. Stellen Sie nur die neue Lok auf das Programmiergleis.
3. Klicken Sie auf „Decoder auslesen“. Hradlo trägt die Adresse ein.

Hat eine Lok in der Liste dieselbe Adresse, nennt Hradlo ihren Namen. Diese Funktion braucht eine
Zentrale, die die gelesenen Werte zurückgibt.

## Loks aus einer Märklin Central Station

Eine Central Station 2 oder 3 kann ihre Lokliste senden:

1. Klicken Sie über der Liste der Loks auf „+“.
2. Klicken Sie auf „Aus der Zentrale lesen“.
3. Wählen Sie die Lok. Hradlo trägt den Namen, den Decoder und die Adresse ein.
4. Klicken Sie auf „Speichern“.

Sie können den Decoder DCC, Motorola oder mfx auch selbst wählen. Die Adresse einer mfx-Lok ist die
Nummer, die ihr die Central Station gegeben hat (SID). Motorola-Loks haben nur die Funktionen F0 bis
F4. Programmieren kann Hradlo nur DCC-Decoder.

## Zugnummer

Eine Lok kann die Nummer ihres Zuges haben, zum Beispiel „Os 3712“:

1. Klicken Sie in der Zeile der Lok auf „…“ und dann auf „Lok bearbeiten“.
2. Geben Sie die „Zugnummer“ ein.
3. Klicken Sie auf „Speichern“.

Gleisplan und Abfahrtstafel zeigen dann diese Nummer statt des Namens. Die Liste der Loks und der
Fahrregler zeigen den Namen und die Nummer. Meldungen verwenden den Namen der Lok.

## Geschwindigkeiten und Anhaltezeiten

Jede Lok hat eigene Geschwindigkeiten und Anhaltezeiten. Ihr Fahrplan und „Senden…“ benutzen sie.

1. Klicken Sie in der Zeile der Lok auf „…“ und dann auf „Lok bearbeiten“.
2. Stellen Sie auf der Registerkarte „Fahrt“ die Geschwindigkeit in Bahnhöfen und auf der Strecke ein.
3. Geben Sie unter „Anhaltezeiten“ die Sekunden von der Einfahrt bis zum Stillstand ein.
4. Klicken Sie auf „Speichern“.

Ein Gleis kann von links und von rechts verschiedene Zeiten haben. Ändern Sie die Geschwindigkeit in
Bahnhöfen, berechnet Hradlo die Zeiten neu. Ohne [gemessene
Geschwindigkeit](#geschwindigkeit-messen) ist das nur eine Schätzung. Klicken Sie auf „Ursprüngliche
Zeiten behalten“, um die alten Zeiten zu behalten.

Gleispläne aus älteren Versionen haben diese Werte in den Fahrplänen. Hradlo verschiebt sie zu den
Loks. Hatte ein Fahrplan für dasselbe Gleis und dieselbe Seite zwei Zeiten, benutzt Hradlo die kürzere
und meldet das. Wählen Sie dann unter „Lok bearbeiten“ die richtige Zeit.

![Die Registerkarte „Fahrt“: Geschwindigkeiten und Anhaltezeiten](../../images/de/driving.webp)

## Angaben zum Modell

Hradlo kann Angaben zum Modell aufbewahren: Baureihe und Nummer, Bahngesellschaft, Epoche,
Hersteller, Artikelnummer und eine Notiz. Sie haben keinen Einfluss auf die Fahrt.

1. Klicken Sie in der Zeile der Lok auf „…“ und dann auf „Lok bearbeiten“.
2. Klicken Sie auf die Registerkarte „Modell“ und geben Sie ein, was Sie aufbewahren möchten.
3. Klicken Sie auf „Speichern“.

## Wo eine Lok steht

Ein Melder meldet, dass ein Gleis besetzt ist. Er meldet nicht, welche Lok dort steht. Geben Sie
Hradlo daher an, wo die Lok steht:

1. Klicken Sie in der Zeile der Lok auf „…“ und dann auf „Wo sie steht…“.
2. Klicken Sie im Gleisplan auf das Gleis.

Der Gleisplan zeigt dann auf diesem Gleis den Namen der Lok. Wenn Sie die Lok von Hand steuern,
wandert der Name mit ihr in die nächsten Abschnitte. Er wandert auch auf eine Drehscheibe mit einem
Melder.

Für einen Zug auf dem Heimatgleis seines Fahrplans ist das nicht nötig. Im Automatikbetrieb kennt
Hradlo den Standort jedes Zuges.

Ein Fragezeichen hinter dem Namen bedeutet, dass Hradlo nicht sicher ist. Beispiele:

- Zwei Loks fuhren gleichzeitig neben demselben Abschnitt.
- Der Melder sieht die Lok länger als 4 Sekunden nicht.
- Hradlo war geschlossen, und die Lok steht jetzt vielleicht woanders.

Führen Sie die beiden Schritte noch einmal aus, um den Standort zu berichtigen. Haben Sie die Lok
von der Anlage genommen, klicken Sie statt auf das Gleis auf „Nicht auf der Anlage“.

Im Simulator versetzen diese Schritte die Lok selbst. „Nicht auf der Anlage“ entfernt sie, und ihr
Gleis wird frei. Klicken Sie auf ein freies Gleis, um sie zurückzustellen. Halten Sie die Lok zuerst
an.

Der Name dient nur Ihrer Information. Fahrstraßen und Automatikbetrieb richten sich nach den
Meldern.

## Mehrere Loks in einem Zug

Sie können weitere Loks an eine Lok kuppeln. Klicken Sie in ihrer Zeile auf „…“ und dann auf „Lok
bearbeiten“. Die erste Lok führt dann den Zug. Sie übernehmen, fahren, halten und geben alle
gemeinsam ab. Das gilt für die Steuerung von Hand und für Fahrpläne. Jede gekuppelte Lok hat diese
Einstellungen:

- **umgedreht**: Die Lok steht andersherum als die erste.
- **Geschwindigkeit in Prozent**: Die Lok ist langsamer oder schneller als die erste.
- **gleiche Funktionen**: Die Lok verwendet dieselben Funktionen wie die erste.

Eine gekuppelte Lok können Sie nicht einzeln fahren. Gibt die Zentrale eine davon an einen anderen
Fahrregler, hält der ganze Zug an, und Hradlo gibt ihn ab. Sie können die Kupplung nur ändern,
solange niemand den Zug steuert. Hradlo ändert die Decoder nicht. Daher funktioniert die Kupplung
mit jeder Zentrale.

![Einstellungen einer Lok: Name, Adresse, Icon und eine gekuppelte Lok](../../images/de/vehicle.webp)

## Wagen mit Decoder

Klicken Sie über der Liste auf „+“, um einen Wagen anzulegen, zum Beispiel einen mit Licht. Wählen
Sie bei „Art“ „Wagen mit Decoder“.
Ein Wagen hat einen Namen, eine Adresse, ein Icon und Namen von Funktionen. Sie können einen
Wagen nicht fahren. Seine Zeile steht unter den Loks. Sie hat Schaltflächen für höchstens drei
Funktionen mit einem Namen. Klicken Sie auf „…“ und dann auf „Funktionen“, um alle zu sehen. Auch
eine [Regel](rules.md) kann diese Funktionen verwenden. Sie können den Decoder des Wagens auch
programmieren.

Wählen Sie bei „Fährt mit der Lok“ die Lok, die den Wagen zieht. Die angehakten Funktionen sind an,
solange Sie oder ein Fahrplan diese Lok steuern. Der Wagen hat keinen Einfluss auf den Zug. Verliert
die Zentrale den Wagen, fährt der Zug weiter. Eine ECoS steuert nur die Decoder in ihrer eigenen
Liste.

![Einstellungen eines Wagens mit Decoder](../../images/de/wagon.webp)

## Geschwindigkeit messen

Hradlo kann die wirkliche Geschwindigkeit einer Lok messen:

1. Klicken Sie in der Zeile der Lok auf „…“ und dann auf „Geschwindigkeit und Anhalten“.
2. Klicken Sie auf „Geschwindigkeit messen…“.
3. Klicken Sie im Gleisplan auf ein Ziel. Der Weg muss über eine Strecke ohne Weichen führen.
4. Messen Sie die Längen der Gleise mit einem Maßband und geben Sie sie ein. Das Ergebnis ist
   nur so genau wie diese Längen.
5. Wählen Sie die höchste Geschwindigkeit und starten Sie die Messung. Bleiben Sie bei der Lok.

Die Lok fährt mehrmals hin und zurück. Jede Fahrt ist schneller, bis zur höchsten Geschwindigkeit.
Alle Sicherungen gelten wie bei einem normalen Zug. Klicken Sie auf „Messung beenden“, beendet die
Lok ihre Fahrt und hält an. Ergebnisse über der Bahnhofsgeschwindigkeit können einige Prozent zu
niedrig sein, weil die Lok auf dem gemessenen Abschnitt beschleunigt.

Nach der Messung zeigt der Fahrregler die Geschwindigkeit des echten Zuges in km/h. Er verwendet den
[Maßstab der Anlage](layout-plan.md#maßstab-der-anlage). Ohne Maßstab zeigt er cm/s. Wenn Sie die
[Geschwindigkeit in Bahnhöfen](#geschwindigkeiten-und-anhaltezeiten) ändern, berechnet Hradlo die
neuen Anhaltezeiten aus den gemessenen Geschwindigkeiten.

## An der richtigen Stelle anhalten

Nach der Messung fragt Hradlo Sie, wo die Lok angehalten hat:

1. Geben Sie den Abstand vom Anfang des Gleises bis zur Spitze der Lok ein.
2. Geben Sie ein, wie weit vor dem Ende des Gleises die Lok halten soll.
3. Klicken Sie auf „Zeiten berechnen“. Hradlo zeigt die alten und die neuen Zeiten.
4. Haken Sie die Zeiten an, die Sie ändern wollen. Klicken Sie dann auf „Angehakte Zeiten
   übernehmen“.
5. Beobachten Sie die erste Fahrt mit den neuen Zeiten.

Geben Sie für diese Funktion beim Bearbeiten des Gleisplans die Längen der Gleise ein.

## Betriebsstunden und Reinigung

Klicken Sie in der Zeile der Lok auf „…“ und dann auf „Lok bearbeiten“. Die Registerkarte
„Instandhaltung“ zeigt die Betriebsstunden, insgesamt und seit der letzten Reinigung der Räder. Nach der gewählten Zahl von
Stunden steht in der Liste neben dem Namen „Räder reinigen“. Am Anfang sind für alle Loks 10 Stunden
eingestellt, 0 bedeutet nie. Klicken Sie nach der Reinigung der Räder auf „Gereinigt“. Der Simulator zählt seine eigenen
Stunden.

## Einträge zur Instandhaltung

Hradlo kann eine Liste der Arbeiten an einer Lok führen, zum Beispiel Öl oder neue Haftreifen:

1. Klicken Sie in der Zeile der Lok auf „…“ und dann auf „Lok bearbeiten“.
2. Schreiben Sie auf der Registerkarte „Instandhaltung“, was gemacht wurde.
3. Klicken Sie auf „Eintrag hinzufügen“. Hradlo ergänzt Datum und Betriebsstunden.

Klicken Sie zum Entfernen auf „Löschen“ und dann auf „Wirklich löschen?“. Der Simulator hat eigene Einträge.

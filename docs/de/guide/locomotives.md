# Loks und Wagen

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

![Einstellungen einer Lok: Name, Icon, Funktionen und eine gekuppelte Lok](../../images/de/vehicle.webp)

## Wagen mit Decoder

Klicken Sie über der Liste auf „Hinzufügen“, um einen Wagen anzulegen, zum Beispiel einen mit Licht.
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
4. Messen Sie die Längen der Abschnitte mit einem Maßband und geben Sie sie ein. Das Ergebnis ist
   nur so genau wie diese Längen.
5. Wählen Sie die höchste Geschwindigkeit und starten Sie die Messung. Bleiben Sie bei der Lok.

Die Lok fährt mehrmals hin und zurück. Jede Fahrt ist schneller, bis zur höchsten Geschwindigkeit.
Alle Sicherungen gelten wie bei einem normalen Zug. Klicken Sie auf „Messung beenden“, beendet die
Lok ihre Fahrt und hält an. Ergebnisse über der Bahnhofsgeschwindigkeit können einige Prozent zu
niedrig sein, weil die Lok auf dem gemessenen Abschnitt beschleunigt.

Nach der Messung zeigt der Fahrregler die Geschwindigkeit des echten Zuges in km/h. Er verwendet den
Maßstab, den Sie dort wählen. Ohne Maßstab zeigt er cm/s. [Senden Sie einen Zug auf ein
Gleis](automatic-operation.md#einen-zug-auf-ein-gleis-senden) mit einer anderen Geschwindigkeit,
berechnet Hradlo die neue Anhaltezeit aus den gemessenen Geschwindigkeiten.

## An der richtigen Stelle anhalten

Nach der Messung fragt Hradlo Sie, wo die Lok angehalten hat:

1. Geben Sie den Abstand vom Anfang des Gleises bis zur Spitze der Lok ein.
2. Geben Sie ein, wie weit vor dem Ende des Gleises die Lok halten soll.
3. Klicken Sie auf „Zeiten berechnen“. Hradlo zeigt die alten und die neuen Zeiten des Fahrplans.
4. Haken Sie die Zeiten an, die Sie ändern wollen. Klicken Sie dann auf „Angehakte Zeiten
   übernehmen“.
5. Beobachten Sie die erste Fahrt mit den neuen Zeiten.

Geben Sie für diese Funktion beim Bearbeiten des Gleisplans die Längen der Gleise ein.

## Betriebsstunden und Reinigung

„Wartung“ steht über der Liste der Loks. Sie zeigt die Betriebsstunden jeder Lok, insgesamt und seit
der letzten Reinigung der Räder. Nach der gewählten Zahl von Stunden wird die Schaltfläche gelb. Sie
zeigt dann, wie viele Loks eine Wartung brauchen. Am Anfang sind 10 Stunden eingestellt, 0 bedeutet
nie. Klicken Sie nach der Reinigung der Räder auf „Gereinigt“. Der Simulator zählt seine eigenen
Stunden.

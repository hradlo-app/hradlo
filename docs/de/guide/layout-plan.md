# Gleisplan

Sie bearbeiten Gleise, Weichen, Signale, Beschriftungen und Loks in der Anwendung. Klicken Sie dazu
auf „Mehr“ und dann auf „Gleisplan bearbeiten“.

![Bearbeiten des Gleisplans mit einer gewählten Weiche und ihren Eigenschaften](../../images/de/editor.webp)

Stellt sich eine Weiche auf die falsche Seite, wählen Sie sie beim Bearbeiten aus. Haken Sie dann
„Umgekehrt verdrahtet“ an. Bei einem Signal sehen Sie dort eine Tabelle mit Befehlen. Hradlo sendet
diese Befehle unverändert.

## Gleise und Weichen beim Bearbeiten

So zeichnen Sie ein Gleis:

1. Klicken Sie auf „+ Gleis“.
2. Klicken Sie Punkt für Punkt in den Gleisplan.
3. Doppelklicken Sie auf den letzten Punkt, um das Gleis zu beenden.

Um eine Weiche einzusetzen, klicken Sie auf „+ Weiche“ und dann in den Gleisplan. Zeichnen Sie die
Gleise mindestens bis an die Enden des Weichensymbols. Zwei Weichen können auch direkt nebeneinander
liegen. Berühren sich ihre Stränge, verbindet Hradlo sie.

Die Taste `R` dreht die ausgewählte Weiche, das Signal oder das Gleis. Ein Signal gilt dann für die
Gegenrichtung. Ein Gleis dreht sich um 90 Grad.

Sie können zuerst den Gleisplan zeichnen und die Meldernummern später eintragen. Beim Bearbeiten hebt
Hradlo jedes Gleis ohne Meldernummer hervor. Ist nichts ausgewählt, zeigt das Formular die Zahl
dieser Gleise.

## Weichen, Melder, Signale und Lichter

Die Registerkarten neben der Liste der Loks zeigen alle Weichen, Melder, Signale und Lichter. Jede
Zeile zeigt den Zustand und die Schaltflächen. Klicken Sie auf „Bearbeiten“ oder doppelt auf die
Zeile, um eine Weiche, einen Melder oder ein Signal im Gleisplan zu bearbeiten. Bei einem Melder
zeigt die Zeile auch die Zahl der Änderungen und der kurzen Kontaktverluste seit dem Start.

Verliert ein Melder den Kontakt, stellen Sie für seinen Abschnitt eine Verzögerung ein. Die
Einstellung heißt „Freimeldung verzögern um“. Der höchste Wert ist 60 s. Der Abschnitt bleibt dann
besetzt, bis der Melder so lange frei meldet. Eine Verzögerung bis 4 s hält keinen Zug auf, weil
eine Fahrstraße vor dem Auflösen immer 4 s wartet.

Die Registerkarte „Melder“ zählt auch die Kontaktverluste, die die Verzögerung verdeckt. Für
„besetzt“ gibt es keine Verzögerung, weil Züge sonst zu spät anhalten.

## Lichter

Die Registerkarte „Lichter“ zeigt die Lichter der Anlage, zum Beispiel Straßenlampen. Klicken Sie
auf „Hinzufügen“, um ein Licht anzulegen. Geben Sie einen Namen und die Adresse eines Ausgangs an
einem Zubehörmodul ein. Lichter und Weichen verwenden denselben Adressbereich. Hradlo zeigt den
letzten bekannten Zustand, bis die Zentrale einen anderen meldet. Nach dem Start sendet Hradlo dem
Licht keinen Befehl.

Haken Sie „Nach Modellzeit“ an, geben Sie eine Zeit zum Einschalten und eine zum Ausschalten ein.
Geben Sie zum Beispiel 18:00 und 6:00 ein. Nach dem Start stellt Hradlo das Licht dann nach der
aktuellen [Modellzeit](automatic-operation.md#abfahrten-nach-der-uhr) ein. Schalten Sie das Licht
von Hand, bleibt es bis zu seiner nächsten Zeit in diesem Zustand.

![Die Registerkarte Lichter](../../images/de/lights.webp)

## Drehscheiben und Schiebebühnen

So fügen Sie eine Drehscheibe hinzu:

1. Klicken Sie beim Bearbeiten des Gleisplans auf „+ Drehscheibe“. Klicken Sie dann im Gleisplan auf
   die Mitte der Drehscheibe.
2. Zeichnen Sie die Gleise bis an den Rand der Drehscheibe. Sie erscheinen in ihren Eigenschaften.
3. Geben Sie für jedes Gleis den Befehl ein, der die Brücke dorthin bewegt. Adresse und Stellung
   bestimmt der Decoder der Drehscheibe.
4. Geben Sie bei Bedarf einen Befehl für das andere Ende der Brücke ein. Sie können stattdessen
   einen Befehl für eine halbe Drehung der Drehscheibe eingeben.
5. Geben Sie die „Längste Drehzeit“ ein. So lange nach einem Befehl nimmt Hradlo an, dass sich die
   Brücke bewegt.

Haken Sie „Schiebebühne“ an, bewegt sich die Brücke seitlich und dreht sich nicht.

![Eine Drehscheibe mit drei Gleisen beim Bearbeiten des Gleisplans](../../images/de/turntable.webp)

Klicken Sie in der Bedienoberfläche auf ein Gleis, bewegt sich die Brücke dorthin. Klicken Sie noch
einmal auf das Gleis, kommt das andere Ende der Brücke dorthin. Die Markierung auf der Brücke
unterscheidet ihre Enden. Die Registerkarte „Weichen“ hat dieselben Funktionen. Nach dem Start und
nach einer unterbrochenen Verbindung kennt Hradlo die Lage der Brücke erst nach dem ersten Befehl.

Steht ein Zug über dem Rand der Brücke, kann er bei einer Bewegung der Brücke entgleisen. In diesen
Fällen fragt Hradlo Sie daher zuerst:

- Die Brücke und das Gleis an der Brücke sind besetzt.
- Das Gleis an der Brücke ist besetzt, und die Brücke hat keinen Melder.
- Hradlo kennt die Lage der Brücke nicht, und kein Melder meldet die Brücke frei.

Fahrstraßen und automatische Züge enden auf dem letzten Gleis vor der Drehscheibe. Fahren Sie von
Hand auf die Brücke.

## Aufteilung der Bedienoberfläche

Diese Funktionen stehen in der Kopfzeile unter „Mehr“:

- das Bearbeiten des Gleisplans
- die Abfahrtstafel
- das Aussehen des Gleisplans
- die Sprache
- der Startbildschirm

Die Schaltflächen zum Hinzufügen einer Lok und zum Programmieren eines Decoders stehen über der
Liste der Loks.

Ziehen Sie an der Lücke über oder neben einem Teil unter dem Gleisplan, um seine Größe zu ändern.
Ebenso ändern Sie die Breite der Formulare neben dem Gleisplan. Ein Doppelklick auf die Lücke stellt
die übliche Größe wieder her. Hradlo merkt sich die Größen.

Die Zeile ganz unten zeigt die letzte Meldung. Klicken Sie auf diese Zeile, um alle Meldungen neben
den Fahrreglern zu sehen. Solange ein Zug eine Störung hat, bleibt sein Name in dieser Zeile.

Die Kopfzeile zeigt den Namen und die Adresse der Zentrale. Beim Bearbeiten des Gleisplans können
Sie einen anderen Namen eingeben.

## Vergrößerung und Ansichten

Sie vergrößern den Gleisplan auf eine dieser Arten:

- mit dem Mausrad
- mit zwei Fingern
- mit den Schaltflächen in der Ecke des Gleisplans
- mit den Tasten `+` und `-`

Die Taste `0` zeigt den ganzen Gleisplan. Ziehen Sie einen vergrößerten Gleisplan, um ihn zu
verschieben.

Eine große Anlage kann Ansichten haben. Das sind Registerkarten über dem Gleisplan, die Teile der
Anlage zeigen, zum Beispiel einen Bahnhof. So fügen Sie eine Ansicht hinzu:

1. Vergrößern Sie den Gleisplan auf den Teil.
2. Klicken Sie auf „+ Ansicht“.
3. Geben Sie einen Namen ein.

Mit „Ansicht bearbeiten“ können Sie den Namen ändern, den sichtbaren Teil speichern oder die Ansicht
löschen. Die Taste `0` zeigt wieder die ganze Ansicht. Ansichten ändern nur die Anzeige. Eine
Fahrstraße kann von einer Ansicht in eine andere führen. Jede offene Seite kann eine andere Ansicht
zeigen, zum Beispiel auf einem Telefon.

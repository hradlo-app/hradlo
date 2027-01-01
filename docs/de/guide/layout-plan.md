# Gleisplan

Sie bearbeiten Gleise, Weichen, Signale, Beschriftungen und Loks in der Anwendung. Klicken Sie dazu
auf die drei Punkte („Mehr“) und dann auf „Gleisplan bearbeiten“.

![Bearbeiten des Gleisplans mit einer gewählten Weiche und ihren Eigenschaften](../../images/de/editor.webp)

Stellt sich eine Weiche auf die falsche Seite, wählen Sie sie beim Bearbeiten aus. Haken Sie dann
„Umgekehrt verdrahtet“ an. Bei einem Signal sehen Sie dort eine Tabelle mit Befehlen. Hradlo sendet
diese Befehle unverändert.

## Gleise und Weichen beim Bearbeiten

So zeichnen Sie ein Gleis:

1. Klicken Sie auf „+ Gleis“.
2. Klicken Sie Punkt für Punkt in den Gleisplan.
3. Doppelklicken Sie auf den letzten Punkt, um das Gleis zu beenden.
4. Klicken Sie auf den ersten Punkt des nächsten Gleises, oder beenden Sie das Zeichnen mit `Esc`.

Das Ende eines Gleises rastet am nächsten Strang einer Weiche oder am Ende eines anderen Gleises ein.
Ein Ring zeigt die Stelle. Mit der Taste `Alt` rastet das Gleis nicht ein. Ein fast
waagerechtes oder senkrechtes Gleis richtet Hradlo gerade aus.

Ein Bahnhofsgleis mit schrägen Enden zeichnen Sie als ein Gleis:

1. Klicken Sie auf den Strang der ersten Weiche.
2. Klicken Sie auf die beiden Ecken des Gleises. Hradlo richtet sie nach den Strängen aus.
3. Doppelklicken Sie auf den Strang der zweiten Weiche.

Liegt das Ende eines Gleises in der Mitte eines anderen Gleises, setzt Hradlo dort eine Weiche ein. Um
eine Weiche von Hand einzusetzen, klicken Sie auf „+ Weiche“ und dann in den Gleisplan. Zeichnen Sie ein
Gleis an jeden Strang der Weiche. Ein gelber Ring markiert einen Strang ohne Gleis. Eine Weiche mit
einem solchen Strang kann Hradlo nicht verwenden. Zwei Weichen können auch direkt nebeneinander
liegen. Berühren sich ihre Stränge, verbindet Hradlo sie.

Eine neue Weiche teilt das Gleis darunter in zwei Teile. Beide Teile behalten die Meldernummer. Hat
jeder Teil einen eigenen Melder, geben Sie die zweite Nummer ein. Die Länge in cm teilt Hradlo nach
der Zeichnung auf. Korrigieren Sie sie, wenn Sie die echten Längen kennen.

So zeichnen Sie eine Verbindung zwischen zwei parallelen Gleisen:

1. Zeichnen Sie die Gleise 4 Rasterpunkte voneinander entfernt.
2. Klicken Sie auf „+ Weiche“ und dann auf das erste Gleis.
3. Klicken Sie auf „+ Weiche“ und dann auf das zweite Gleis, 2 Punkte daneben.
4. Drehen Sie beide Weichen mit der Taste `R`, bis sich die abzweigenden Stränge berühren.
5. Stellen sich beide Weichen zusammen, geben Sie die gleiche Adresse ein und klicken Sie auf „Verbinden“.

Für eine doppelte Gleisverbindung fügen Sie zwei weitere Weichen in der anderen Richtung hinzu. Die
Liste der Weichen zeigt solche Weichen als eine, mit einem Symbol. Hat jede Weiche ihren eigenen
Befehl, lassen Sie die Adressen verschieden.

Manche Weichen haben keinen Antrieb, ein Zug von hinten stellt ihre Zungen um. Wählen Sie eine solche Weiche
aus und haken Sie „Ohne Antrieb, ein Zug von hinten stellt sie um“ an. Hradlo sendet ihr dann keine Befehle.
Eine Fahrstraße über sie stellt es nur von hinten ein, nie gegen die Spitze.

Gleise dürfen sich kreuzen. Diese Dinge lehnt Hradlo beim Bearbeiten ab und nennt den Grund:

- ein Gleis quer über eine Weiche
- ein Gleis auf einem anderen Gleis
- ein schiefes Gleis zwischen zwei festen Enden
- zwei Weichen an derselben Stelle
- ein Signal auf einer Weiche

Verschieben Sie etwas an eine solche Stelle, setzt Hradlo es zurück.

## Einen Teil des Gleisplans verschieben

Sie können mehrere Dinge zusammen verschieben, zum Beispiel einen ganzen Bahnhof:

1. Klicken Sie auf die Schaltfläche mit den Ecken eines Quadrats neben „Auswählen und verschieben“.
2. Ziehen Sie ein Rechteck über den Bahnhof.
3. Ziehen Sie eines der ausgewählten Dinge an die neue Stelle.

Das Rechteck können Sie auch mit der Taste `Shift` ziehen. Mit `Shift` und einem Klick fügen Sie ein
Ding zur Auswahl hinzu oder entfernen es. Die Taste `Delete` löscht die Auswahl.

Die Gleise, die aus der Auswahl hinausführen, bleiben verbunden. Hradlo verlängert sie oder legt einen
Bogen hinein. Fehlt der Platz für den Bogen, stellt Hradlo die Auswahl zurück. Wählen Sie dann einen
größeren Teil, oder verschieben Sie ihn an eine andere Stelle. Die Fahrstraßen und Fahrpläne ändern
sich nicht.

Setzen Sie ein Signal nahe an ein Gleis, rückt Hradlo es genau auf das Gleis. Das gilt auch, wenn Sie
ein Signal oder eine Weiche ziehen. Mit der Taste `Alt` rastet es nicht ein.

Die Taste `R` dreht die ausgewählte Weiche, das Signal oder das Gleis. Ein Signal gilt dann für die
Gegenrichtung. Ein Gleis dreht sich um 90 Grad.

Sie können zuerst den Gleisplan zeichnen und die Meldernummern später eintragen. Beim Bearbeiten hebt
Hradlo jedes Gleis ohne Meldernummer hervor.

Beim Bearbeiten zeigt der Gleisplan nicht, welche Gleise besetzt sind. Um eine Meldernummer zu prüfen,
wählen Sie das Gleis aus. Unter der Nummer zeigt Hradlo, ob es besetzt oder frei ist.

Eine Weiche übernimmt den Melder des Gleises, auf dem sie liegt, auch wenn Sie seine Nummer später
eintragen. Ist dieser Melder besetzt, fragt Hradlo vor dem Stellen der Weiche nach. Sie können die
Gleise im Formular der Weiche ändern: Mit dem Kreuz entfernen Sie ein Gleis. Mit „Gleis“ und dem
Pluszeichen und einem Klick im Gleisplan fügen Sie eines hinzu.

## Prüfung des Gleisplans

Hradlo findet die Fehler, die Zugfahrten verhindern. Ihre Zahl steht auf der Schaltfläche „Prüfung des
Gleisplans“. So beheben Sie die Fehler:

1. Klicken Sie beim Bearbeiten auf „Prüfung des Gleisplans“.
2. Klicken Sie auf einen Fehler. Hradlo zeigt seine Stelle im Gleisplan.
3. Steht unter dem Fehler eine Schaltfläche, klicken Sie darauf. „Weiche einsetzen“ setzt zum Beispiel die Weiche ein.
4. Steht dort keine Schaltfläche, korrigieren Sie den Gleisplan von Hand.

Ein Fehler ist zum Beispiel ein Gleis ohne Meldernummer oder eine falsch gedrehte Weiche. Hat ein Gleis
ein freies Ende, klicken Sie auf „Es ist ein Stumpfgleis“ oder verbinden Sie das Ende.

Eine Weiche darf nicht den Melder des Abschnitts haben, in dem Züge vor ihr warten. Hradlo stellt sie
nicht, solange das Zugende in den vorigen Abschnitt reicht. Ein solcher Zug würde für immer warten.
Die Prüfung zeigt deshalb diese Weiche. Korrigieren Sie sie auf eine dieser Arten:

- Gehört die Weiche zum nächsten Abschnitt, wählen Sie bei ihr dessen Gleis.
- Stimmt der Melder mit der Anlage überein, stellen Sie beim Signal „Bei Halt anhalten nach“ ein.
  Geben Sie so viele Sekunden ein, dass der ganze Zug im Abschnitt ist und vor der Weiche hält.

## Maßstab der Anlage

Hradlo verwendet den Maßstab für Geschwindigkeiten in km/h und für die wirklichen Längen in der
„Statistik“. So stellen Sie ihn ein:

1. Klicken Sie beim Bearbeiten auf eine leere Stelle im Gleisplan.
2. Wählen Sie den „Maßstab der Anlage“.
3. Klicken Sie auf „Gleisplan speichern“.

Sie können ihn auch in der „Statistik“ und nach einer Messung wählen. Es ist immer derselbe Wert.

## Rückmeldung der Weichen

Manche Weichen haben Kontakte, die die Lage der Zungen melden. Schließen Sie diese Kontakte an freie
Eingänge eines Rückmelders an. Hradlo weiß dann, ob sich eine Weiche wirklich gestellt hat. So stellen
Sie die Rückmeldung ein:

1. Wählen Sie beim Bearbeiten die Weiche aus.
2. Wählen Sie unter „Rückmeldung“ „Ein Melder“ oder „Zwei Melder“.
3. Geben Sie die Nummern der Melder ein. Kein Abschnitt darf dieselbe Nummer haben.
4. Wählen Sie bei einem Melder die Lage, in der der Kontakt geschlossen ist.
5. Speichern Sie den Gleisplan.

Ein Melder ist in der einen Lage geschlossen und in der anderen offen. Zwei Melder erkennen auch eine
Weiche, die zwischen den Lagen stehen blieb. Haben zwei Weichen dieselbe Adresse, verwenden Sie zwei
Melder. Ein Melder merkt nicht, dass sich nur eine davon gestellt hat.

Mit Rückmeldung macht Hradlo Folgendes:

- Der Gleisplan zeigt die wirkliche Lage, auch nach dem Start und nach dem Stellen von Hand.
- Das Signal zeigt erst Fahrt, wenn die Kontakte alle Weichen der Fahrstraße bestätigen.
- Kommt in 3 s keine Bestätigung, sendet Hradlo den Befehl noch einmal. Das geschieht nur, wenn kein
  Zug auf der Weiche steht.
- Bewegt sich die Weiche auch dann nicht, wird sie orange und das Signal bleibt auf Halt.
- Verliert eine Weiche in einer eingestellten Fahrstraße für 1 s ihre Lage, geht das Signal auf Halt.

Sie können das im Simulator ausprobieren. Im Beispiel haben die Weichen 5, 13 und 14 eine Rückmeldung.
Klicken Sie auf der Registerkarte „Weichen“ auf „Störung“. Die Weiche bleibt dann, wo sie ist. Um sie
zu reparieren, klicken Sie noch einmal auf „Störung“.

## Weichen, Melder, Signale und Lichter

Die Registerkarten neben der Liste der Loks zeigen alle Weichen, Melder, Signale und Lichter. Jede
Zeile zeigt den Zustand und die Schaltflächen. Klicken Sie auf „Bearbeiten“ oder doppelt auf die
Zeile, um eine Weiche, einen Melder oder ein Signal im Gleisplan zu bearbeiten. Bei einem Melder
zeigt die Zeile auch die Zahl der Änderungen und der kurzen Kontaktverluste seit dem Start.

Bei einer Weiche zeigt ein Symbol die Stellung wie im Gleisplan. Eine Lücke steht an dem Strang, auf
den die Weiche nicht gestellt ist. Das Symbol ist grün, wenn eine Fahrstraße die Weiche verschließt.
Es ist orange, wenn die Weiche sich nicht gestellt hat.

Verliert ein Melder den Kontakt, stellen Sie für seinen Abschnitt eine Verzögerung ein. Die
Einstellung heißt „Freimeldung verzögern um“. Der höchste Wert ist 60 s. Der Abschnitt bleibt dann
besetzt, bis der Melder so lange frei meldet. Eine Verzögerung bis 4 s hält keinen Zug auf, weil
eine Fahrstraße vor dem Auflösen immer 4 s wartet.

Die Registerkarte „Melder“ zählt auch die Kontaktverluste, die die Verzögerung verdeckt. Für
„besetzt“ gibt es keine Verzögerung, weil Züge sonst zu spät anhalten.

## Lichter

Die Registerkarte „Lichter“ zeigt die Lichter der Anlage, zum Beispiel Straßenlampen. Klicken Sie
auf „+“, um ein Licht anzulegen. Geben Sie einen Namen und die Adresse eines Ausgangs an
einem Zubehörmodul ein. Lichter und Weichen verwenden denselben Adressbereich. Hradlo zeigt den
letzten bekannten Zustand, bis die Zentrale einen anderen meldet. Nach dem Start sendet Hradlo dem
Licht keinen Befehl.

Haken Sie „Nach Modellzeit“ an, geben Sie eine Zeit zum Einschalten und eine zum Ausschalten ein.
Geben Sie zum Beispiel 18:00 und 6:00 ein. Nach dem Start stellt Hradlo das Licht dann nach der
aktuellen [Modellzeit](automatic-operation.md#abfahrten-nach-der-uhr) ein. Schalten Sie das Licht
von Hand, bleibt es bis zu seiner nächsten Zeit in diesem Zustand.

![Die Registerkarte Lichter](../../images/de/lights.webp)

### Umschalter

Ein Umschalter hat zwei Stellungen, zum Beispiel für die Speisung eines Gleises von zwei Seiten. So fügen
Sie ihn hinzu:

1. Klicken Sie auf der Registerkarte „Lichter“ auf „+“.
2. Wählen Sie „Umschalter mit zwei Stellungen“.
3. Geben Sie die Adresse und einen Namen für jede Stellung ein.
4. Fügen Sie die Gleise unter „Nicht umschalten, wenn diese Gleise besetzt sind“ hinzu.

Ist eines dieser Gleise besetzt oder führt eine Fahrstraße darüber, schaltet Hradlo nicht um. Anders
als bei einer Weiche lässt sich dieser Befehl auch nicht bestätigen.

## Bahnsteige, Brücken und Bahnübergänge

Bahnsteige, Brücken und Stege sind nur eine Zeichnung. Auf die Züge haben sie keinen Einfluss. So
fügen Sie sie hinzu:

1. Klicken Sie beim Bearbeiten auf „+ Bahnsteig“. Klicken Sie dann im Gleisplan auf die Stelle.
2. Ziehen Sie die Enden der Linie an die richtigen Stellen.
3. Drücken Sie die Taste `R`, um die Linie zu drehen.

Für einen Bahnübergang klicken Sie auf „+ Bahnübergang“ und dann auf das Gleis. Ziehen Sie die Enden
der Straße an die richtigen Stellen. Auch das ist nur eine Zeichnung. Hradlo steuert die Schranken
nicht und zeigt nicht, ob sie geschlossen sind. Das Aussehen „Relaisstellpult (ČSD)“ zeigt
Bahnübergänge auf dem Stellpult nicht.

## Fahrtrichtung auf der Strecke

Ein Pfeil neben der Strecke zeigt die Richtung der Fahrstraße, die dort eingestellt ist. Er gilt für
die ganze Strecke zwischen den nächsten Weichen. So sehen Sie auch einen Zug, der im anderen Bahnhof
abfährt. Ohne Fahrstraße zeigt der Pfeil auf beide Seiten. Hat die Strecke eine
[Erlaubnis](train-routes.md#erlaubnis-der-strecke), zeigt ein grauer Pfeil die offene Richtung. So fügen Sie
ihn hinzu:

1. Klicken Sie beim Bearbeiten auf „+ Pfeil“. Klicken Sie dann auf die Strecke beim
   Einfahrsignal.
2. Drücken Sie die Taste `R`, um den Pfeil auf die andere Seite des Gleises zu setzen.

Das Aussehen „Relaisstellpult (ČSD)“ zeigt die Pfeile auf dem Stellpult nicht.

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
Bei einer Drehscheibe in DCC-EX ist das anders.

DCC-EX kann eine Drehscheibe selbst steuern, zum Beispiel EX-Turntable. Hradlo zeigt dann die Lage
und die Bewegung, die DCC-EX meldet. So richten Sie das ein:

1. Wählen Sie auf dem Startbildschirm DCC-EX als Zentrale.
2. Geben Sie in den Eigenschaften der Drehscheibe „Nummer der Drehscheibe in DCC-EX“ ein.
3. Geben Sie für jedes Gleis seine Position in DCC-EX ein, von 1 bis 48.
4. Geben Sie bei Bedarf eine andere Position für das andere Ende der Brücke ein.

Meldet DCC-EX das Ende der Bewegung nicht innerhalb der „Längsten Drehzeit“, weist Hradlo Sie darauf
hin. Die Lage der Brücke ist dann unbekannt. DCC-EX kann auch eine Drehscheibe mit einem gewöhnlichen
Zubehördecoder verwenden. Dieser Decoder meldet die Bewegung nicht, daher wartet Hradlo die ganze
„Längste Drehzeit“ ab.

Steht ein Zug über dem Rand der Brücke, kann er bei einer Bewegung der Brücke entgleisen. In diesen
Fällen fragt Hradlo Sie daher zuerst:

- Die Brücke und das Gleis an der Brücke sind besetzt.
- Das Gleis an der Brücke ist besetzt, und die Brücke hat keinen Melder.
- Hradlo kennt die Lage der Brücke nicht, und kein Melder meldet die Brücke frei.

Fahrstraßen und automatische Züge enden auf dem letzten Gleis vor der Drehscheibe. Fahren Sie von
Hand auf die Brücke.

## Aufteilung der Bedienoberfläche

Diese Funktionen stehen in der Kopfzeile unter den drei Punkten („Mehr“):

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

In einem kleinen Fenster oder auf einem kleinen Bildschirm stehen alle Registerkarten in einer Zeile.
Hradlo zeigt dann unter dem Gleisplan nur den gewählten Teil. Der Pfeil am Ende der Zeile blendet
diesen Teil aus, und der Gleisplan wird größer. Ein Klick auf den Pfeil oder eine Registerkarte
zeigt den Teil wieder. Auch ein größerer Touchscreen hat diesen Pfeil.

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

# Automatikbetrieb

Die Liste „Loks“ steht unter dem Gleisplan. Sie zeigt jede Lok mit ihrer Geschwindigkeit, ihrem
Zustand und ihren Schaltflächen:

- „Steuern“ öffnet den Fahrregler der Lok neben der Liste. Sie können mehrere Fahrregler öffnen.
- „Senden…“ schickt die Lok einmal auf ein Gleis.
- „Fahrplan starten“ startet den Fahrplan der Lok.

Diese drei Schaltflächen stehen immer in der Zeile. Eine graue Schaltfläche können Sie gerade nicht
verwenden. Die Schaltfläche „…“ enthält weitere Funktionen:

- „Fahrplan“ ändert den Fahrplan oder legt einen neuen an.
- „Lok bearbeiten“ öffnet die Einstellungen der Lok. Ein Doppelklick auf die Zeile tut dasselbe.
- „Funktionen“ gibt es, während der Zug automatisch fährt.

![Die Liste der Loks mit ihren Schaltflächen und ein Fahrregler](../../images/de/locomotives.webp)

Eine Lok kann ein Icon haben. Die Liste und der Fahrregler zeigen dieses Icon. Ohne Icon zeigt die
Liste eine graue Lok. Klicken Sie in den
Einstellungen der Lok auf „Icon“. Es gibt 26 Arten von Fahrzeugen. Ein Icon zeigt die Art des
Fahrzeugs, nicht das genaue Modell. Sie können seine zwei Farben jederzeit ändern.

Stellen Sie einen Zug auf sein Heimatgleis und klicken Sie auf „Fahrplan starten“, um ihn zu
starten. Der Zug stellt seine Fahrstraßen selbst ein und wiederholt seinen Fahrplan. Klicken Sie auf
„Fahrplan beenden“, fährt der Zug noch nach Hause. Der Gleisplan zeigt die Namen der Züge.

In Abschnitten mit Weichen hält ein Zug seine Bahnhofsgeschwindigkeit. Bei der Ausfahrt beschleunigt
er 5 Sekunden nach dem Erreichen des letzten dieser Abschnitte. Im Abschnitt vor dem nächsten
Bahnhof bremst er ab.

Sie können die Geschwindigkeit auch in einem einzelnen Abschnitt einstellen:

1. Wählen Sie im Editor das Gleis.
2. Wählen Sie die „Geschwindigkeit automatischer Züge“.

- **Streckengeschwindigkeit des Zuges**: Der Zug beschleunigt hier. Das ist die übliche Einstellung.
- **Streckengeschwindigkeit mit Begrenzung**: Der Zug fährt nicht schneller als unter „Höchstens (km/h)“
  eingetragen. Das ist die Geschwindigkeit des echten Zuges.
- **Bahnhofsgeschwindigkeit des Zuges**: Der Zug beschleunigt hier nicht.

Für eine Begrenzung in km/h muss Hradlo den [Maßstab](layout-plan.md#maßstab-der-anlage) und die
[gemessene Geschwindigkeit](locomotives.md#geschwindigkeit-messen) der Lok kennen. Sonst fährt der Zug hier mit
Bahnhofsgeschwindigkeit. Langsamer fährt ein Zug nie, weil davon seine Anhaltezeiten abhängen. Für
Züge, die Sie von Hand steuern, gilt die Einstellung nicht.

Ist der Abschnitt mit den ersten Weichen eines Bahnhofs lang, kann ein Zug darin auf das
Einfahrsignal warten:

1. Verschieben Sie im Editor das Einfahrsignal in diesen Abschnitt, direkt vor die Weiche.
2. Geben Sie beim Signal „Bei Halt anhalten nach (s)“ ein, zum Beispiel 8.

Der Zug bremst dann erst in diesem Abschnitt ab. Zeigt das Signal Halt, hält der Zug nach dieser
Zeit an. Die Zeit zählt ab der Einfahrt in den Abschnitt. Der Zug muss vor der Weiche anhalten,
beobachten Sie deshalb die ersten Fahrten.

Diese Zeit gilt für alle Loks. Eine schnellere oder langsamere Lok kann eine eigene haben. Fügen Sie in
ihren [Anhaltezeiten](locomotives.md#geschwindigkeiten-und-anhaltezeiten) das Gleis vor dem Signal hinzu.
Hradlo verwendet dann diese Zeit und nicht die des Signals.

## Funktionen

„Funktionen“ in der Zeile eines fahrenden Zuges zeigt sein Licht, seine Geräusche und andere
Funktionen. Sie können sie während der Fahrt jederzeit verwenden. Sie können Funktionen auch im
Fahrplan wählen. Hradlo schaltet sie einmal ein, beim Start des Zuges.

Eine Lok hat die Funktionen F0 bis F28. Hradlo zeigt immer F0 bis F8, alle Funktionen mit einem
Namen und alle eingeschalteten Funktionen. Klicken Sie auf „Mehr“, um die anderen Funktionen zu
sehen. Geben Sie die Namen in den Einstellungen der Lok ein.

LocoNet meldet den Zustand von F9 bis F28 nicht. Hradlo zeigt daher die letzte Änderung seit seinem
Start, von Hradlo oder von einem anderen Fahrregler. Hat eine Funktion über F8 einen Namen oder
steht sie in einem Fahrplan, können Version 0.2.6 und ältere den Gleisplan nicht öffnen.

Eine Lok kann kurz den Strom verlieren, zum Beispiel auf einem schmutzigen Gleis. Sie fährt dann
manchmal ohne Licht und Geräusche weiter. Hradlo sendet daher alle eingeschalteten Funktionen alle 5
Sekunden erneut an LocoNet. Die Liste der gesendeten Befehle zeigt das nicht.

## Einen Fahrplan bearbeiten

Klicken Sie für einen Fahrplan auf die Gleise, auf denen der Zug hält. Jeder Halt hat eine
Wartezeit. Jedes Gleis hat eine Zeit von der Einfahrt bis zum Stillstand. Hat ein Zug zu früh oder
zu spät gehalten, klicken Sie auf „später“ oder „früher“. Jeder Klick ändert diese Zeit um eine
halbe Sekunde. Kann ein Zug den Fahrplan nicht fahren, meldet Hradlo das sofort.

Die Geschwindigkeiten und die Anhaltezeiten gehören zur
[Lok](locomotives.md#geschwindigkeiten-und-anhaltezeiten). Ändern Sie eine Anhaltezeit im Fahrplan,
ändert Hradlo sie bei der Lok.

Fügen Sie zum Rangieren im Fahrplan einen Halt hinter den Weichen ein und stellen Sie seine Wartezeit
auf 0. Der Zug wechselt dort die Richtung. Wechselt er sie direkt hinter einer Weiche, muss auch der
Abschnitt nach diesem Halt frei sein.

Der Gleisplan hebt die ganze Fahrt hervor. Ein kleiner Zug zeigt die Fahrt schneller als in
Wirklichkeit. Solange der Fahrplan offen ist, zeigt der Gleisplan keine besetzten Gleise und keine
eingestellten Fahrstraßen. Sie haben keinen Einfluss auf den Fahrplan.

![Ein Fahrplan wird bearbeitet, der Weg des Zuges ist im Gleisplan hervorgehoben](../../images/de/timetable.webp)

## Einen Zug auf ein Gleis senden

Sie können einen Zug einmal auf ein Gleis schicken, ohne Fahrplan:

1. Klicken Sie in der Zeile der Lok auf „Senden…“.
2. Klicken Sie im Gleisplan auf das Ziel. Hradlo sucht den Weg und hebt ihn hervor. Ein kleiner Zug
   zeigt die Fahrt.
3. Klicken Sie auf „Losfahren“. Der echte Zug stellt seine Fahrstraßen ein und hält am Ziel.

![Der Weg zum gewählten Gleis vor der Abfahrt des Zuges](../../images/de/send.webp)

- Sie können auf mehrere Gleise klicken. Der Zug fährt in dieser Reihenfolge darüber. Das letzte
  Gleis ist das Ziel. Klicken Sie noch einmal darauf, um es zu entfernen.
- Soll der Zug unterwegs halten, haken Sie bei einem Gleis „hält hier an“ an. Geben Sie die Zahl der
  Sekunden ein. Danach fährt der Zug von selbst weiter.
- Muss der Zug die Richtung wechseln, fügt Hradlo dafür eine Stelle hinzu. Wollen Sie eine andere
  Stelle, klicken Sie darauf und haken Sie „wechselt hier die Fahrtrichtung“ an.
- Auf ein anderes Gleis desselben Bahnhofs fährt der Zug durch Rangieren. Er fährt hinter die
  Weichen, wechselt die Richtung und kommt zurück. Soll er um die Anlage fahren, entfernen Sie den
  Haken bei „im Bahnhof rangieren, nicht außen herum fahren“.
- Führt der kürzeste Weg über eine Kehrschleife, nimmt der Zug die Schleife. Er kann dann zweimal
  über dasselbe Bahnhofsvorfeld fahren. Nach der Schleife steht die Lok andersherum.
- Vor der ersten Fahrt weiß Hradlo nicht, wie herum eine Lok steht. Es sagt Ihnen das. Prüfen Sie,
  ob die Einstellung „Lok vorwärts“ oder „Lok rückwärts“ stimmt. Hradlo merkt sich dann die
  Richtung, auch nach einer Kehrschleife und nach dem Beenden. Fahren Sie die Lok von Hand weg,
  prüfen Sie die Einstellung erneut.
- Wenn möglich, meidet der Weg besetzte Gleise. Steht etwas auf dem Weg, wartet der Zug am Anfang,
  bis er den ganzen Weg fahren kann.
- Hat der Zug zu früh oder zu spät gehalten, ändern Sie für die nächste Fahrt „hält nach“. Hradlo
  speichert diese Zeit bei der Lok.

![Rangieren: Der Zug fährt hinter die Weichen und kommt auf ein anderes Gleis zurück](../../images/de/shunting.webp)

Der Zug bleibt am Ziel. Hradlo hält das Gleis für ihn frei, bis Sie eines davon tun:

- Sie schicken den Zug auf ein anderes Gleis.
- Sie starten auf seinem Heimatgleis seinen Fahrplan.
- Sie klicken auf „Abschnitte freigeben“, zum Beispiel nachdem Sie den Zug von der Anlage genommen
  haben.

Klicken Sie vor der Abfahrt auf „Fahrt abbrechen“, um die Fahrt abzubrechen. Klicken Sie unterwegs
auf „Übernehmen“, um den Zug anzuhalten. Sie steuern ihn dann von Hand.

Ein Melder erkennt nicht, ob das Ende eines Zuges eine Weiche verlassen hat. Hradlo bietet daher nie
einen Weg an, auf dem sich eine Weiche im gerade befahrenen Abschnitt bewegen muss.

## Warten und Störungen

Züge warten so aufeinander, dass sie sich nie dauerhaft blockieren. Nach einer Störung hält der Zug
an, und seine Abschnitte bleiben verschlossen. Beispiele für eine Störung:

- Der Zug ist nicht angekommen.
- Ein anderer Fahrregler hat eine Weiche gestellt.

Prüfen Sie den Zug. Klicken Sie dann auf „Abschnitte freigeben“.

## Einen Bahnhof örtlich bedienen

Sie können Fahrdienstleiter eines Bahnhofs sein, während die anderen Bahnhöfe automatisch bleiben. In
diesem Bahnhof stellen dann Sie die Fahrstraßen ein. Die Züge fahren von selbst, wenn ihr Signal Fahrt
zeigt.

Legen Sie zuerst fest, welche Gleise zum Bahnhof gehören:

1. Wählen Sie beim Bearbeiten des Gleisplans die Gleise des Bahnhofs und seine Weichen aus.
2. Füllen Sie „Bahnhof“ aus. Bei Gleisen auf der Strecke lassen Sie das Feld leer.
3. Speichern Sie den Gleisplan.

Ein Signal gehört zum Bahnhof der Gleise um es herum. Im Formular des Signals können Sie einen
anderen Bahnhof auswählen.

So bedienen Sie einen Bahnhof:

1. Öffnen Sie neben den Fahrreglern die Registerkarte „Bahnhöfe“ und wählen Sie den Bahnhof aus.
2. Klicken Sie auf „Örtlich bedienen“.
3. Wenn ein anderer Bahnhof einen Zug anbietet, klicken Sie auf „Annehmen“ oder „Ablehnen“. Der Zug
   fährt erst ab, wenn Sie ihn annehmen.
4. Um die Fahrstraße einzustellen, klicken Sie im Gleisplan auf das Einfahrsignal und dann auf das
   Gleis.
5. Um den Zug zum nächsten Bahnhof zu schicken, klicken Sie auf „Anbieten“.
6. Wenn dieser ihn annimmt, klicken Sie im Gleisplan auf das Ausfahrsignal und dann auf das
   Streckengleis.

Die Zeile des Zuges zeigt die Gleise aus seinem Fahrplan. Sie können eine Fahrstraße einstellen, bevor
der Zug zum Signal kommt. Sie können einen Zug auch anbieten und seine Ausfahrt einstellen, bevor er
hält. Der Zug hält dann wie gewohnt und wartet auf seine Abfahrt. Wechselt der Zug im Bahnhof die
Richtung, warten Sie, bis er hält. Eine Fahrstraße im Voraus verschließt die Strecke, andere Züge
warten deshalb vielleicht länger.

Wenn Sie nicht jeden Zug einzeln annehmen wollen, haken Sie den Bahnhof bei „Züge selbsttätig annehmen
aus“ an. Die Züge aus diesem Bahnhof fahren dann ohne Rückfrage ab, und Sie stellen nur ihre
Fahrstraßen ein. Ein Zug ohne Fahrstraße hält an Ihrem Einfahrsignal. „Andere“ sind Züge von Gleisen
ohne Bahnhof. Einen Zug können Sie weiterhin ablehnen, bis er abfährt. Die Einstellung gilt, bis Sie
Hradlo schließen.

Ein automatischer Bahnhof nimmt einen Zug an, wenn die Strecke und eines seiner Gleise frei sind. Sie
können auch ein Gleis wählen, das nicht im Fahrplan steht. Wenn der Zug von dort nach seinem Fahrplan
nicht weiterfahren kann, lehnt Hradlo die Fahrstraße ab.

Ein Zug, der auf Sie wartet, blockiert die anderen Züge nicht. Einen angenommenen Zug können Sie
ablehnen, bis er abfährt. Hradlo verschließt weiter die Fahrstraßen und überwacht die Abschnitte.
„Alle Züge anhalten“ hält auch die Züge in Ihrem Bahnhof an.

Die Zeile eines Zuges zeigt seine Abfahrt aus Ihrem Bahnhof nach dem Fahrplan und seine Verspätung.
Eine geschätzte Zeit hat das Zeichen `~`. Hat der Fahrplan keine Abfahrt nach der Uhr, zeigt die Zeile
keine Zeit.

Um die örtliche Bedienung zu beenden, klicken Sie auf „Zurückgeben“. Nach einem Neustart von Hradlo
sind alle Bahnhöfe automatisch.

## Abfahrten nach der Uhr

Klicken Sie in der Kopfzeile auf „Modellzeit“, um die Uhr der Anlage zu öffnen. Die Uhr zeigt die
Modellzeit und ihre Geschwindigkeit, von 1× bis 10× der echten Zeit. Am Anfang
sind 6× eingestellt. Sie können die Uhr auch
anhalten. Die Modellzeit steht, solange der Automatikbetrieb angehalten oder die Gleisspannung aus
ist. Die Züge bekommen dadurch keine Verspätung.

![Einstellungen der Modellzeit](../../images/de/clock.webp)

Haken Sie bei einem Halt „Abfahrt nach der Uhr“ an, hat der Halt eine Abfahrtszeit. Der Zug wartet
auf diese Zeit. Ein verspäteter Zug fährt so bald wie möglich ab, und Hradlo zeigt seine Verspätung.
Der Fahrplan wiederholt sich regelmäßig, zum Beispiel alle 60 Minuten. Eine Abfahrt um 6:20 ist dann
auch eine Abfahrt um 7:20 und 8:20. An einem Halt ohne Abfahrtszeit wartet der Zug die eingegebene
Zahl von Sekunden.

Die Abfahrtstafel zeigt die nächsten Abfahrten eines Bahnhofs. Sie zeigt Zeit, Zug, Ziel, Gleis und
Verspätung. Sie finden sie auf der Registerkarte „Abfahrtstafel“ neben „Fahrregler“. Die
Schaltfläche mit dem Pfeil auf der Tafel öffnet sie in einem eigenen Fenster. Dieses Fenster können
Sie auch aus der Uhr öffnen.

Die Tafel zeigt die Züge mit mindestens einer Abfahrt nach der Uhr. Sie zeigt auch deren andere
Halte. Bei einem Halt ohne Abfahrtszeit schätzt Hradlo die Zeit nach der letzten Fahrt. Eine
geschätzte Zeit hat das Zeichen `~`. Steht der Zug schon im Bahnhof,
blinkt seine Zeile in den letzten zwei Minuten der Modellzeit vor der Abfahrt.

Schalten Sie „Steuerung von weiteren Geräten erlauben“ ein, um die Tafel auf einem anderen Gerät zu
öffnen. Öffnen Sie dann die Adresse mit `/board` am Ende. Die Tafel zeigt nur die Abfahrten. Sie
ersetzt keine offene Bedienoberfläche, siehe [Sicherungen](safeguards.md).

![Die Abfahrtstafel](../../images/de/board.webp)

## Wo die Züge standen

Während automatische Züge fahren, speichert Hradlo ihre Positionen. Es speichert auch das Gleis, auf
das Sie einen Zug gesendet haben. Nach dem nächsten Start zeigt es Ihnen diese Positionen zusammen mit
den Daten der Melder. Führen Sie dann diese Schritte aus:

1. Vergleichen Sie die Liste mit der Anlage.
2. Lassen Sie nur die Züge angehakt, die wirklich dort stehen.
3. Bestätigen Sie die Liste.
4. War ein Zug unterwegs, klicken Sie auf „Weiter“. Bis dahin ist der Automatikbetrieb angehalten.

Die Züge fahren dann von ihren Positionen weiter. Bringen Sie einen Zug, den Sie nicht bestätigt
haben, von Hand auf sein Heimatgleis.

Hradlo merkt sich auch die Richtung jeder Lok. Steht ein Zug auf seinem Heimatgleis falsch herum für
seinen Fahrplan, fragt Hradlo Sie vor dem Start.

Die Positionen liegen neben dem Gleisplan in `layout.trains.json`. Der Simulator hat seine eigene
Datei `layout.simulated-trains.json`. Seine Züge, Weichen und Decoder speichert er in
`layout.simulator.json`. Klicken Sie auf „Züge nach Hause stellen“, um die simulierten Züge auf ihre
Heimatgleise zurückzusetzen.

Hradlo merkt sich auch die letzten Stellungen der Weichen. Der Gleisplan zeigt die letzte Stellung,
bis die Zentrale die Weiche meldet. Der Hinweistext enthält dann „zuletzt vor dem Beenden“. Wegen
dieser Stellung sendet Hradlo der Zentrale nichts. Vor jeder Fahrstraße stellt es die Weiche immer
neu.

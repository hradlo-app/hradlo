# Fahrstraßen

So stellen Sie eine Fahrstraße ein:

1. Klicken Sie auf das Gleis, auf dem der Zug steht, oder auf das Signal vor dem Zug.
2. Klicken Sie auf eines der hervorgehobenen Gleise.
3. Fragt Hradlo nach der Richtung, wählen Sie sie aus.

Hradlo stellt die Weichen, verschließt die Fahrstraße und stellt das Signal auf Fahrt. Hinter dem
Zug löst es die Fahrstraße Abschnitt für Abschnitt auf. Ein Abschnitt ist erst nach 4 s ohne Zug
frei, weil Züge für kurze Momente den Kontakt verlieren.

![Das gewählte Gleis eines Zuges und die hervorgehobenen Gleise, zu denen eine Fahrstraße gestellt werden kann](../../images/de/route.webp)

Ist das Zielgleis besetzt, fragt Hradlo zuerst nach. Dann stellt es die Fahrstraße ein, das Signal
bleibt aber auf Halt. Sobald das Gleis frei ist, geht das Signal von selbst auf Fahrt.

Mit dem Ersatzsignal lassen Sie einen Zug auf das besetzte Gleis. Das Signal braucht dafür einen Befehl.

1. Klicken Sie auf das Signal am Anfang der eingestellten Fahrstraße.
2. Klicken Sie auf „Ersatzsignal“.
3. Bestätigen Sie den Befehl.

Der Zug fährt dann auf Sicht. Einen Zug, den Sie von Hand steuern, hält Hradlo vor den stehenden
Fahrzeugen nicht an.

Solange eine Fahrstraße eingestellt ist, sind nur die Gleise auf dem Weg des Zuges rot. Ohne Fahrstraße
ist der ganze besetzte Abschnitt rot.

### Wartende Fahrstraßen

Kann Hradlo eine Fahrstraße nicht sofort einstellen, nennt es den Grund. Mit „Warten lassen“ kommt sie in
die Warteschlange. Hradlo stellt sie ein, sobald es möglich ist. Eine Leiste über dem Gleisplan zeigt die
wartenden Fahrstraßen und ihre Gründe. Mit dem Kreuz daneben entfernen Sie eine Fahrstraße.

Wartende Fahrstraßen haben keinen Vorrang vor automatischen Zügen. „Alle Züge anhalten“ leert die
Warteschlange. Hradlo leert sie auch, wenn die Gleisspannung ausgeht oder die Verbindung abbricht.

## Die Tabelle der Fahrstraßen

Hradlo findet alle möglichen Fahrstraßen im Gleisplan, Sie müssen sie nicht eingeben. In der Tabelle
sehen Sie alle und können einzelne sperren:

1. Klicken Sie auf die drei Punkte („Mehr“) und dann auf „Gleisplan bearbeiten“.
2. Klicken Sie auf „Fahrstraßen“.
3. Klicken Sie auf den Namen eines Ziels. Hradlo zeigt die Fahrstraße im Gleisplan.
4. Entfernen Sie das Häkchen bei einer Fahrstraße, die nicht verwendet werden soll.
5. Klicken Sie auf „Gleisplan speichern“.

Eine gesperrte Fahrstraße stellt Hradlo nicht ein, auch nicht für automatische Züge. Die Tabelle
zeigt auch Fahrstraßen über gerade gezeichnete Gleise. Speichern können Sie den Gleisplan nur, wenn keine Fahrstraße eingestellt und kein Zug im Automatikbetrieb ist.

Wollen Sie jede Fahrstraße freigeben, haken Sie „Nur freigegebene Fahrstraßen verwenden“ an. Eine
Fahrstraße, die nach einer Änderung des Gleisplans dazukommt, wartet dann auf Ihre Freigabe. Die
„Prüfung des Gleisplans“ weist darauf hin.

![Die Tabelle der Fahrstraßen. Die gewählte Fahrstraße hat zwei Bedingungen: eine Weiche und ein Gleis](../../images/de/routes.webp)

### Bedingungen einer Fahrstraße

Eine Fahrstraße kann mehr brauchen als ihre eigenen Gleise und Weichen. So fügen Sie eine Bedingung hinzu:

1. Klicken Sie in der Tabelle auf das Ziel. Der Gleisplan zeigt die Fahrstraße und ihre Bedingungen.
2. Klicken Sie auf „Weiche oder Gleis“ mit dem Pluszeichen.
3. Klicken Sie im Gleisplan auf eine Weiche oder ein Gleis, oder wählen Sie aus der Liste.
4. Wählen Sie den Zustand, den die Fahrstraße braucht.

Mit dem Kreuz daneben entfernen Sie eine Bedingung. Die Zustände sind:

- **Gerade** oder **Abzweigend** bei einer Weiche: Hradlo stellt auch diese Weiche und verschließt sie mit
  der Fahrstraße. Das eignet sich für eine Schutzweiche, über die ein anderer Zug von der Seite käme.
- **Frei** bei einem Gleis: Die Fahrstraße lässt sich nur einstellen, wenn dieses Gleis frei ist. Bis sie
  aufgelöst ist, führt keine andere dorthin. Wird es vor der Abfahrt besetzt, geht das Signal auf Halt.
- **Besetzt** bei einem Gleis: Die Fahrstraße lässt sich nur einstellen, wenn dort ein Zug steht.

Hat der Gleisplan eine Strecke mit Erlaubnis, können Sie auch „Die Strecke muss die Erlaubnis vorher
haben“ anhaken. Die Fahrstraße lässt sich dann nur einstellen, wenn die Strecke schon für ihre Richtung
offen ist. Ohne diese Bedingung wechselt die Fahrstraße die Richtung selbst. Lesen Sie dazu
[Erlaubnis der Strecke](#erlaubnis-der-strecke).

## Hinweise und Sperrungen

An ein Gleis oder eine Weiche können Sie einen Hinweis hängen:

1. Klicken Sie im Gleisplan mit der rechten Maustaste auf das Gleis oder die Weiche.
2. Geben Sie einen Text ein.
3. Haken Sie „Gleis sperren, keine Fahrstraße kann dorthin führen“ an, um das Gleis zu sperren.
4. Klicken Sie auf „Speichern“.

Wählen Sie das Gleis zuerst aus, können Sie auch in der Leiste auf „Hinweis…“ klicken.

Im Aussehen JOP hat ein Gleis mit Hinweis einen türkisen Hintergrund, ein gesperrtes Gleis einen braunen. Die
anderen zeigen einen Hinweis mit einem gelben Schild und eine Sperrung mit einem gelben Kreuz. Im IECC hat ein
gesperrtes Gleis statt des Kreuzes blaue Ränder. Führt eine Fahrstraße
über ein Gleis mit Hinweis, zeigt Hradlo ihn und fragt zuerst nach. Auf ein gesperrtes Gleis führt keine
Fahrstraße, auch nicht für automatische Züge. Ein Zug, der dort steht, kann abfahren.

Eine gesperrte Weiche bleibt in ihrer Stellung, niemand kann sie stellen. Hradlo stellt dann nur
Fahrstraßen ein, die diese Stellung brauchen. Hinweise und Sperrungen bleiben nach dem Schließen des
Programms erhalten. Zum Entfernen öffnen Sie sie wieder und klicken Sie auf „Entfernen“.

## Erlaubnis der Strecke

Eine eingleisige Strecke kann eine Erlaubnis haben. Sie ist dann nur für eine Richtung offen. Ein Zug
kann einen Bahnhof nur in dieser Richtung verlassen.

1. Klicken Sie beim Bearbeiten auf „+ Pfeil“. Klicken Sie dann auf die Strecke beim Einfahrsignal.
2. Wählen Sie den Pfeil aus und haken Sie „Die Strecke hat eine Erlaubnis“ an.

Stellen Sie eine Fahrstraße für die Gegenrichtung ein, wechselt Hradlo die Richtung. Die ganze Strecke
muss dafür frei sein. Ohne Fahrstraße wechseln Sie die Richtung mit einem Klick auf den Pfeil.

Bei freier Strecke ist der Pfeil grau. Ist dort eine Fahrstraße oder ein Zug, ist er blau. Neben dem
Pfeil sehen Sie den automatischen Zug auf der Strecke. Hat er eine Abfahrt nach der Uhr, steht dort auch
die Zeit. Fährt der Zug zu spät ab, ist die geplante Zeit grau und die tatsächliche gelb.

Eine Strecke mit [Selbstblock](#selbstblock) für beide Richtungen hat ihre Erlaubnis auch ohne Pfeil.

## Rangieren

Beim Rangieren kommt ein Zug auf ein anderes Gleis desselben Bahnhofs. Er fährt dabei nicht um die
Anlage.

1. Klicken Sie auf das Gleis, auf dem der Zug steht, oder auf das Signal vor dem Zug.
2. Klicken Sie auf „Rangieren“.
3. Klicken Sie auf den hervorgehobenen Abschnitt hinter den Weichen.
4. Fahren Sie den Zug in diesen Abschnitt, bis er ganz hinter den Weichen steht.
5. Wechseln Sie die Richtung des Zuges.
6. Stellen Sie eine Fahrstraße auf das neue Gleis ein.

Das Signal zeigt „Rangieren erlaubt“. Auch der Abschnitt nach dem hervorgehobenen muss frei sein,
weil der Zug zu spät halten kann. Die Schaltfläche „Rangieren“ erscheint nur dort, wo Rangieren
möglich ist.

„Senden…“ macht alle diese Schritte von selbst. Lesen Sie dazu
[Automatikbetrieb](automatic-operation.md#einen-zug-auf-ein-gleis-senden).

Bei „Senden…“ fährt der Zug zuerst weiter, bis der ganze Abschnitt mit den Weichen frei ist. Im
Automatikbetrieb notiert Hradlo, wie lange jede Lokomotive für einen Abschnitt braucht. Nach zwei
Fahrten durch den Abschnitt mit der Bahnhofsgeschwindigkeit hält der Zug, sobald er hinter den Weichen
ist. Einmal Rangieren hin und zurück sind zwei solche Fahrten. Das ist eine Schätzung mit Reserve. Ist
eine Lokomotive viel langsamer als sonst, reinigen Sie vor dem Rangieren ihre Räder.

## Züge ohne Signale

Züge fahren auch ohne Signale. Hat der Gleisplan keine Signale, verwendet Hradlo nur die Melder. Ein
Zug kann auf jedem Gleis halten, das einen Melder hat. In einem kurzen Abschnitt mit Weichen hält er
nicht.

„Senden…“, Fahrpläne und von Hand eingestellte Fahrstraßen funktionieren ohne Signale.

Fügen Sie einem solchen Gleisplan Signale hinzu, können Züge weiterhin auch auf einem Gleis ohne Signal
halten. Sie können das ändern, damit Fahrstraßen nur an Signalen beginnen und enden:

1. Zeichnen Sie Signale an allen Gleisen, auf denen Züge halten.
2. Wählen Sie beim Bearbeiten des Gleisplans nichts aus.
3. Entfernen Sie das Häkchen bei „Züge dürfen auch auf einem Gleis ohne Signal halten“.

Im Beispiel und in Gleisplänen mit Signalen aus Version 0.2.24 und älter ist diese Option ausgeschaltet.

## Signalbegriffe

Das Signal am Anfang einer Fahrstraße zeigt von selbst den richtigen Begriff. Im Signalsystem
der ČSD und SŽ ist das:

| Nächstes Signal | Gerade | Über eine abzweigende Weiche |
|---|---|---|
| erlaubt die Fahrt | Fahrt | Geschwindigkeit 40 und Fahrt |
| erlaubt 40 km/h | 40 erwarten | Geschwindigkeit 40 und 40 erwarten |
| zeigt Halt oder das Gleis endet | Halt erwarten | Geschwindigkeit 40 und Halt erwarten |

Beim Bearbeiten des Gleisplans hat jede Weiche die Einstellung „Geschwindigkeit über den abzweigenden
Strang, für die Signale“. Sie können 30 bis 160 km/h einstellen. Das Signal zeigt die niedrigste
Geschwindigkeit der abzweigenden Weichen auf der Fahrstraße. Das Signal davor kündigt diese
Geschwindigkeit an, zum Beispiel 80 erwarten. Diese Einstellung ändert nur die Signalbegriffe. Sie
ändert nicht die Geschwindigkeit der Züge.

Der Signalbegriff hängt vom nächsten Signal ab. Er ändert sich, wenn Sie dahinter eine Fahrstraße
einstellen oder wenn ein Zug am nächsten Signal vorbeifährt. Fahrstraßen von Rangiersignalen und
Fahrstraßen auf Nebengleise (gestrichelt) zeigen „Rangieren erlaubt“. Fährt der Zug in die
Fahrstraße ein, geht das Signal auf Halt.

Klicken Sie auf ein Signal, um seinen Begriff und seine Lampen zu sehen. Ohne Fahrstraße können Sie
einen Begriff auch von Hand einstellen, zum Beispiel um das echte Signal zu prüfen. Die Liste zeigt
alle Begriffe. Einen Begriff ohne Befehl können Sie nicht wählen. Diese Begriffe können Sie
nur von Hand einstellen, Hradlo wählt sie nie von selbst:

- Ersatzsignal
- Fahrt auf Sicht
- Zugfahrt erlaubt

Beim Bearbeiten des Gleisplans hat jedes Signal eine Tabelle mit einem Befehl für jeden Begriff. Ein
Befehl ist eine Adresse und eine Stellung. Die Tabelle enthält nur die Geschwindigkeiten der
Weichen im Gleisplan. Tragen Sie nur die Begriffe ein, die das Signal zeigen kann. Hat ein Begriff keinen Befehl, zeigt das Signal den nächsten strengeren Begriff. Ein einfaches
Signal mit Rot und Grün zeigt Grün. Ein Signal ohne Adressen ändert sich nur im Gleisplan und kann
alle Begriffe zeigen.

Ist das nächste Signal näher als der Bremsweg, haken Sie „Das nächste Signal ist näher als der Bremsweg“
an. Das Signal wiederholt dann die Vorankündigung, zum Beispiel Halt erwarten wiederholt. Das Signal
davor zeigt bereits Halt erwarten.

### Selbstblock

Signale können eine lange Strecke in Abschnitte teilen. Mehrere Züge können dann hintereinander fahren.
Bei der echten Bahn arbeiten solche Signale von selbst. So richten Sie ein solches Signal ein:

1. Wählen Sie beim Bearbeiten des Gleisplans das Signal am Ende des Abschnitts aus.
2. Wählen Sie unter „Art“ „Selbstblocksignal“.

Ist der nächste Abschnitt frei, zeigt das Signal von selbst Fahrt, auch ohne Zug. Ist der Abschnitt
besetzt, zeigt es Halt. Es kündigt immer das nächste Signal an. Es zeigt auch Halt, wenn Hradlo einen
Zug davor anhält. Ein von Hand auf Halt gestelltes Signal wartet auf die Taste „An den Selbstblock
zurückgeben“. Züge im Automatikbetrieb fahren weiterhin nur auf verschlossenen Fahrstraßen. Folgt eine
Weiche, zeigt das Signal nur für eine eingestellte Fahrstraße Fahrt.

Im Bild hat das Signal einen weißen Mast, wie es die Vorschrift D1 in Artikel 728 angibt. Artikel 2424
beschreibt die Arbeitsweise dieser Signale.

Eine Strecke kann solche Signale für beide Richtungen haben. Dann ist sie nur für eine Richtung offen, und
die Signale der Gegenrichtung zeigen Halt. Das ist die Erlaubnis der Strecke nach Artikel 2429. Stellen
Sie eine Fahrstraße für die Gegenrichtung ein, wechselt Hradlo die Richtung. Die ganze Strecke muss dafür
frei sein. So wechseln Sie die Richtung ohne Fahrstraße:

1. Klicken Sie auf ein Signal der gesperrten Richtung.
2. Klicken Sie auf „Richtung der Strecke wechseln“.

Ein Pfeil neben der Strecke zeigt die offene Richtung. Zeichnen Sie Signale für beide Richtungen, können
Sie vom Bahnhof nicht mehr von Hand auf diese Strecke rangieren. „Senden…“ kann es weiterhin mit einer
Lokomotive, die den Abschnitt schon zweimal durchfahren hat.

### Decoder mit mehreren Adressen

Manche Decoder setzen einen Begriff aus den Stellungen von 2 bis 5 Adressen zusammen, zum Beispiel
ARD-SCOM-MX. So stellen Sie ein solches Signal ein:

1. Wählen Sie beim Bearbeiten des Gleisplans das Signal aus.
2. Haken Sie „Der Decoder setzt einen Begriff aus mehreren Adressen zusammen“ an.
3. Tragen Sie die Adressen ein, zum Beispiel `200-202` oder `200, 202, 204`. Die erste ist die niedrigste Adresse.
4. Wählen Sie für jeden Begriff die Kombination aus der Tabelle des Decoders.

Jede Kombination hat eine Nummer und die Stellungen ihrer Adressen. Das Zeichen + ist gerade, − ist
abzweigend. In der Nummer zählt die erste Adresse 1, die nächsten 2, 4, 8 und 16.

Zeigt das Signal falsche Begriffe, kann der Decoder die Stellungen umgekehrt haben. Klicken Sie dann auf „+
und − vertauschen“.

Hradlo sendet die Befehle für alle Adressen direkt nacheinander. Stellen Sie den Decoder so ein, dass er auf
alle wartet und erst dann den Begriff ändert. Ein Vorsignal hat dieselben Einstellungen.

## Vorsignale

Ein Vorsignal zeigt im Voraus den Begriff des nächsten Hauptsignals auf dem Gleis. Züge halten dort
nicht. So fügen Sie es hinzu:

1. Klicken Sie beim Bearbeiten des Gleisplans auf „+ Vorsignal“. Klicken Sie dann auf das Gleis vor dem Hauptsignal.
2. Gilt das Vorsignal für Züge nach links, drücken Sie die Taste `R`.
3. Ist es ein zweites Vorsignal nahe am Hauptsignal, haken Sie „Wiederholer“ an.
4. Hat das Vorsignal einen Decoder, tragen Sie die Befehle für seine Begriffe ein.

Lassen Sie die Tabelle leer, ändert sich das Vorsignal nur im Gleisplan. Zwischen einem Vorsignal und
seinem Hauptsignal darf sich das Gleis an keiner Weiche verzweigen. Die Prüfung des Gleisplans zeigt ein
Vorsignal ohne Hauptsignal.

Das Ausfahrsignal des vorigen Bahnhofs warnt nicht vor einem Hauptsignal, das ein Vorsignal hat. Möchten
Sie das Vorsignal nicht zeichnen, haken Sie beim Hauptsignal „Hat ein Vorsignal“ an.

Hat ein Signal einen Befehl für Geschwindigkeit 60, 60 erwarten oder das Ersatzsignal, können
Version 0.2.11 und ältere den Gleisplan nicht öffnen.

Version 0.2.30 und ältere können den Gleisplan nicht öffnen, wenn ein Signal einen Befehl für einen
dieser Begriffe hat:

- eine andere Geschwindigkeit als 40 und 60
- ein wiederholter Begriff
- Fahrt auf Sicht oder Zugfahrt erlaubt

Diese Versionen öffnen auch keinen Gleisplan, in dem ein Begriff mehrere Adressen hat. Das Signalsystem beachten sie nicht.

## Signalsysteme

Ein neuer Gleisplan hat das Signalsystem „ČSD, SŽ und ŽSR, seit 1962“. So ändern Sie es:

1. Öffnen Sie den Gleisplan zum Bearbeiten.
2. Wählen Sie nichts aus.
3. Wählen Sie das System in der Liste „Signalsystem“.
4. Wählen Sie jedes Signal aus und tragen Sie die Befehle für seine Begriffe ein.

Die Liste enthält diese Systeme:

| System | Geschwindigkeiten am Signal | Was es ankündigt |
|---|---|---|
| ČSD, SŽ und ŽSR, seit 1962 | 30 bis 160 km/h | Halt und 40 bis 160 km/h |
| ČSD, 1954 bis 1962 | 40, 60 und 80 km/h | Halt und 40, 60 oder 80 km/h |
| ČSD und SŽ, Formsignale | 40 km/h | Halt |
| DB, H/V-Signale | 30 bis 160 km/h | Halt und 30 bis 160 km/h |
| DB, Ks-Signale | 30 bis 160 km/h | Halt und 30 bis 160 km/h |
| DR, Hl-Signale | 40, 60 und 100 km/h | Halt, 40 oder 60 km/h gemeinsam, 100 km/h |
| ÖBB | 30 bis 160 km/h | Halt und 30 bis 160 km/h |
| PKP | 40, 60 und 100 km/h | Halt, 40 oder 60 km/h gemeinsam, 100 km/h |

Hat ein System eine Geschwindigkeit nicht, verwendet Hradlo die nächste niedrigere des Systems. Eine niedrigere
Geschwindigkeit als 40 erscheint als 40, wenn das System sie nicht hat.

Die Änderung verschiebt nichts im Gleisplan. Gleise, Fahrstraßen und Fahrpläne bleiben gleich. Hradlo behält
die Befehle für Begriffe, die beide Systeme haben. Es behält auch die anderen Befehle, verwendet sie aber
nicht. Kehren Sie zum ersten System zurück, sind sie wieder da.

Die Tabelle eines Signals enthält immer die Begriffe des gewählten Systems. Stellen Sie den Decoder auf
dasselbe System ein. Tragen Sie dann die Adresse und die Stellung ein, die der Decoder für jeden Begriff hat.

Die Tabelle nennt bei jedem Begriff auch die Bezeichnung aus der Vorschrift, zum Beispiel Hl 10, Ks 2, Vr 0 oder S5.

Ersatzsignal und Fahrt auf Sicht können Sie nur von Hand einstellen. Fahrt auf Sicht haben nicht alle Systeme.

Nur die Lichtsignale der ČSD, SŽ und ŽSR haben wiederholte Begriffe. Haken Sie auch in den anderen Systemen „Das
nächste Signal ist näher als der Bremsweg“ an. Das Signal davor kündigt es dann ebenfalls an.

### Haupt- und Vorsignal an einem Mast

In den Systemen H/V und ÖBB sind Haupt- und Vorsignale getrennt, auch wenn sie an einem Mast stehen. Jedes hat eigene
Befehle:

1. Wählen Sie das Hauptsignal aus.
2. Tragen Sie die Befehle für seine Begriffe ein. Sie nennen nur die Geschwindigkeit an diesem Signal.
3. Haken Sie „Hat ein Vorsignal für das nächste Signal am Mast“ an.
4. Tragen Sie in die zweite Tabelle die Befehle für das Vorsignal ein.

Zeigt das Hauptsignal Halt, ist das Vorsignal an seinem Mast dunkel. Hradlo sendet dafür keinen Befehl. Stellen Sie
den Decoder so ein.

Ein Hauptsignal ohne dieses Vorsignal kündigt das nächste Signal nicht an. Zeichnen Sie dann ein Vorsignal vor das
nächste Hauptsignal.

### Begriffe von Hl und PKP

Die Zeile ist die Geschwindigkeit am Signal, die Spalte die Geschwindigkeit am nächsten Signal. Die erste
Bezeichnung gilt für Hl, die zweite für PKP:

| Geschwindigkeit | Höchstgeschwindigkeit | 100 km/h | 40 oder 60 km/h | Halt |
|---|---|---|---|---|
| Höchstgeschwindigkeit | Hl 1, S2 | Hl 4, S3 | Hl 7, S4 | Hl 10, S5 |
| 100 km/h | Hl 2, S6 | Hl 5, S7 | Hl 8, S8 | Hl 11, S9 |
| 60 km/h | Hl 3b, S10a | Hl 6b, S11a | Hl 9b, S12a | Hl 12b, S13a |
| 40 km/h | Hl 3a, S10 | Hl 6a, S11 | Hl 9a, S12 | Hl 12a, S13 |

### Ältere Signale der ČSD

Formsignale zeigen die Geschwindigkeit 40 mit zwei Flügeln. Ein gelber Flügel warnt vor einem Signal auf Halt. Einen
Begriff für das Rangieren haben sie nicht.

Die Lichtsignale von 1954 bis 1962 zeigen für die Geschwindigkeit 40 zwei gelbe Lichter (vjezd odbočkou). Sie sagen
nicht, was das nächste Signal zeigt. Zwei grüne Lichter (průjezd odbočkou) bedeuten Geschwindigkeit 60 oder 80 und
danach Fahrt.

## Vorschriften

Die Signalbegriffe und ihre Lampen richten sich nach diesen Vorschriften:

- ČSD, SŽ und ŽSR seit 1962 und Formsignale: [SŽDC D1](https://profesis.ckait.cz/wp-content/uploads/2020/07/szdc-d1.pdf), die Betriebs- und Signalvorschrift mit den Änderungen 1 bis 4 (2018)
- Dasselbe System in der Slowakei: [ŽSR Z 1](https://www.zsr.sk/dopravcovia/legislativa/legislativa/_/attachment/inline/41f0f5dd-77fd-4649-b179-d22c16539172:0e2a5bdc51350a66f4740f87107508528a561a77/zsr-z-1.pdf) (2011). Seine Lichter für 40 bis 100 km/h sind gleich
- H/V, Ks und Hl: [Richtlinie 301](https://www.dbinfrago.com/resource/blob/13699534/f8aa2f00d7c281a066d7846bbeb1e41a/Ril-301-INB-2027-data.pdf) der DB InfraGO, das Signalbuch. Module 301.0101 und 301.0201 (H/V), 301.0102 (Ks) und 301.0103 (Hl, aus der DV 301)
- ÖBB: [Eisenbahnbau- und -betriebsverordnung](https://www.ris.bka.gv.at/Dokumente/BgblAuth/BGBLA_2014_II_156/BGBLA_2014_II_156.pdf), Anlage 5 (BGBl. II Nr. 156/2014)
- PKP: Instruktion Ie-1 der PKP PLK. Die Quelle war [PKM-03](https://www.pkm-sa.pl/wp-content/uploads/2025/06/PKM-03-20250618.pdf) (2025), die Instruktion einer anderen Bahn mit denselben Signalen
- ČSD von 1954 bis 1962: Vorschrift D1 von 1954. Die Quelle war eine [Beschreibung ihrer Signale](https://vlaky.bestsite.cz/zeleznice/vyvoj-navestidel-csd-cast-iii-1946-1962-2-17.htm), nicht die Vorschrift

Die Bilder der Signale richten sich nach den Abbildungen in diesen Vorschriften. Sie zeigen die Anordnung der
Lampen, die Schilder am Mast und die Geschwindigkeit des Blinkens. Diese nennt nur die tschechische Vorschrift. In den anderen Systemen blinken die Lichter
mit ihrer langsamen Geschwindigkeit.

Hradlo ist für Modellbahnen. Es ersetzt diese Vorschriften nicht.
Hradlo steht mit keiner Bahngesellschaft in Verbindung. Die Namen der Bahnen bezeichnen nur die Signalsysteme.

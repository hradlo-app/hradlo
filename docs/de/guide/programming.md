# Decoder programmieren

So öffnen Sie die Einstellungen eines Decoders:

1. Klicken Sie in der Zeile der Lok auf „…“ und dann auf „Lok bearbeiten“.
2. Klicken Sie auf „Programmierung…“. Haben Sie etwas geändert, speichert Hradlo es zuerst.

Die Seite „Übersicht“ enthält die Einstellungen, die alle Decoder haben:

- Anfahren, Beschleunigen, Bremsen und Höchstgeschwindigkeit
- Richtung
- Adresse
- jede einzelne CV

Hradlo schreibt Änderungen erst in den Decoder, wenn Sie sie bestätigen.

![Aus einer Lok ausgelesene Einstellungen eines Decoders](../../images/de/decoder.webp)

Kennt Hradlo den Typ des Decoders, zeigt es weitere Seiten, zum Beispiel Motor,
Geschwindigkeitstabelle, Funktionen, Licht und Ton. Der Katalog enthält etwa 3 900 Modelle aus 829
Familien. Klicken Sie auf „Erkennen“, um den Typ auf dem Programmiergleis zu finden. Klicken Sie auf
„Wählen“, um den Typ nach seinem Namen zu wählen. Bei manchen Decodern können Sie auch die
Werkswerte wiederherstellen.

- **Auf dem Programmiergleis**: Stellen Sie nur die gewählte Lok dorthin. Hradlo prüft zuerst ihre
  Adresse, damit es nicht in eine falsche Lok schreibt. Es liest jeden Wert vor der Änderung und
  noch einmal danach.
- **Auf dem Hauptgleis**: Hradlo kann Werte schreiben, aber nicht lesen. Die Adresse können Sie dort
  nicht ändern.
- Halten Sie vor dem Programmieren alle Züge und den Automatikbetrieb an.
- Hradlo behält die alten Werte, damit Sie eine Änderung zurücknehmen können. Sie können eine
  Sicherung mit dem Decoder vergleichen und wiederherstellen.
- Sie können Werte aus einem anderen Programm importieren. Hradlo liest die Dateien `.xml` im Ordner
  `roster` dieses Programms. Es findet jede Lok nach ihrer Adresse und übernimmt den Typ ihres
  Decoders.

Werte und Sicherungen liegen neben dem Gleisplan in `layout.decoders.json`. Sie können Werte nur
lesen, wenn die Zentrale sie zurückgibt.

## Zubehörmodule

Die Registerkarte „Module“ neben der Liste der Loks zeigt die Module für Weichen und Signale. So fügen
Sie ein Modul hinzu:

1. Trennen Sie die Loks und das Gleis vom Ausgang für das Programmiergleis.
2. Schließen Sie nur das Modul an diesen Ausgang an. Schließen Sie die Stromversorgung des Moduls
   an.
3. Klicken Sie auf die Registerkarte „Module“ und dann auf „+“.
4. Geben Sie den Namen und die Adresse des Moduls ein, oder importieren Sie seine Dateien.

Kennen Sie die Adresse nicht, klicken Sie auf „Was ist auf dem Programmiergleis?“. Klicken Sie in der
Zeile eines Moduls auf „Bearbeiten“, um seine Einstellungen zu ändern.

Auf dem Hauptgleis schreibt Hradlo nie in Module. Module, die LocoNet zum Programmieren brauchen,
unterstützt Hradlo nicht.

## Der Katalog

Der Katalog enthält keine CVs, die den besonderen Zugriff der Decoder TCS WOW brauchen. Hat ein Text
des Katalogs keine Übersetzung, bleibt er englisch.

Der Katalog ist die Datei `data/decoders/definitions.bin`. Seine Lizenz ist die GNU General Public
License, Version 2. Die Datei
[data/decoders/README.md](https://github.com/hradlo-app/hradlo/blob/main/data/decoders/README.md)
beschreibt seine Herkunft und seine Aktualisierung. Ohne den Katalog zeigt Hradlo nur die Seite, die
alle Decoder gemeinsam haben.

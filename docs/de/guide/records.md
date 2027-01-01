# Meldungen und Aufzeichnungen

## Gesendete Befehle

Die Registerkarte „Gesendete Befehle“ steht neben den Meldungen. Sie zeigt alle Befehle von Hradlo
in Worten und als genaue Bytes. Sie kann auch die Antworten der Zentrale zeigen.

![An die Zentrale gesendete Befehle, in Worten und als Bytes](../../images/de/commands.webp)

## Betriebsaufzeichnung

Hradlo zeichnet auf, was wann geschieht. Die Aufzeichnung enthält Meldungen, Eingaben des Benutzers
und Nachrichten an die Zentrale und von ihr. Die Dateien liegen im Ordner `layout.logs` des
[Profils](profiles.md). Jeder Tag hat seine eigene Datei, zum Beispiel `2026-12-24.txt`. Der
Simulator hat eigene Dateien, zum Beispiel `2026-12-24-simulator.txt`. Hradlo löscht Dateien, die
älter als 14 Tage sind. Erreicht eine Datei 20 MB, fügt Hradlo nur noch Meldungen und Eingaben
hinzu.

So melden Sie einen Fehler:

1. Klicken Sie über den Meldungen auf „Aufzeichnung speichern“. Hradlo schreibt eine Datei in den
   Ordner `layout.logs/reports`.
2. Hängen Sie diese Datei an Ihre Fehlermeldung an.

Die Datei enthält das Ende der Aufzeichnung, den Zustand der Anlage und den Gleisplan. Sie enthält
also Namen aus Ihrem Gleisplan und die Adresse der Zentrale in Ihrem Netz. Hradlo sendet die Datei
nicht.

## Statistik

Hradlo zählt, was auf der Anlage geschieht. Klicken Sie dazu auf die drei Punkte („Mehr“) und dann
auf „Statistik“. Das Fenster hat drei Registerkarten:

- **Übersicht**: Die Länge der Gleise, das längste Gleis, die Bahnhöfe und die Strecke, die
  Züge gefahren sind.
- **Gleise**: Wie oft ein Zug kam, wie lange das Gleis besetzt war, und kurze
  Kontaktverluste.
- **Weichen**: Wie oft jede Weiche umgestellt wurde.

![Das Fenster Statistik](../../images/de/statistics.webp)

Klicken Sie auf den Kopf einer Spalte, um die Tabelle zu sortieren. Viele Ausfälle auf einem
Gleis zeigen, wo Sie die Gleise reinigen sollten.

Wenn Sie den Maßstab wählen, zeigt die Übersicht auch die Längen in Wirklichkeit. Hradlo kennt nur
die Längen, die Sie im Editor des Gleisplans eintragen.

Um ab null zu zählen, klicken Sie auf „Zurücksetzen“ und dann auf „Wirklich zurücksetzen?“. Die
Betriebsstunden der Loks bleiben. Der Simulator hat eigene Zahlen.

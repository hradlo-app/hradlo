# Profile

Hradlo enthält keine eigene Anlage. Jede Anlage ist ein Profil in einem eigenen Ordner auf Ihrem
Computer. Sie wählen das Profil auf dem Startbildschirm.

Das Profil „Beispiel“ ist immer da. Es ist eine kleine Anlage mit drei Bahnhöfen und vier Zügen. Bringt
eine neue Version von Hradlo ein neues Beispiel, aktualisiert Hradlo dieses Profil. Haben Sie das
Beispiel geändert, behält Hradlo Ihr Profil als „Beispiel (bisheriges)“ und fügt das neue hinzu. Das
ursprüngliche Beispiel holen Sie mit „Mehr“ und „Wiederherstellen…“ zurück.

Klicken Sie auf „Neu…“, um ein neues Profil anzulegen. Jedes Profil hat einen eigenen Namen. Ein
neues Profil beginnt mit einer dieser Möglichkeiten:

- mit dem Beispiel
- mit einem leeren Gleisplan
- mit einer Kopie des gewählten Profils, in der Sie Änderungen gefahrlos probieren
- mit einer Datei, zum Beispiel von einem anderen Computer

Weitere Aktionen für das gewählte Profil stehen unter „Mehr“.

![Ein neues Profil beginnt mit einem Beispiel, einem leeren Gleisplan, einer Kopie oder einer Datei](../../images/de/profile.webp)

| System | Ordner mit den Profilen |
|---|---|
| macOS | `~/Library/Application Support/Hradlo/profiles` |
| Windows | `%APPDATA%\Hradlo\profiles` |
| Linux | `~/.config/Hradlo/profiles` |

Den Ordner eines Profils öffnen Sie mit „Mehr“ und „Dateien anzeigen“. Der Ordner enthält:

- den Gleisplan `layout.json` und seine vorige Fassung `layout.backup.json`
- die Werte der Decoder
- die Bilder und die Betriebsstunden der Loks
- die Positionen der Züge
- die [Betriebsaufzeichnung](records.md#betriebsaufzeichnung)

„Löschen…“ entfernt das Profil nicht endgültig. Es verschiebt das Profil in den Ordner `deleted`
neben dem Ordner `profiles`. Alte Versionen von Hradlo kannten nur eine Anlage. Hradlo macht daraus
von selbst ein Profil.

So kopieren Sie ein Profil auf einen anderen Computer:

1. Klicken Sie auf „Mehr“ und dann auf „In eine Datei speichern“. Hradlo schreibt eine Datei
   `.hradlo` in Ihren Ordner mit den Downloads.
2. Kopieren Sie diese Datei auf den anderen Computer.
3. Klicken Sie auf dem anderen Computer auf „Neu…“ und wählen Sie die Datei.

Die Datei enthält den Gleisplan, die Werte der Decoder mit ihren Sicherungen, die Bilder und die
Daten der Loks. Sie enthält nicht die Positionen der Züge und die Aufzeichnungen. Sie können die
Datei auch als Sicherung aufheben.

**Der Simulator verwendet die Anlage des gewählten Profils.** Sie können jede Änderung des
Gleisplans dort sofort nach dem Speichern probieren. Der Simulator berechnet die Längen der Gleise
aus der Zeichnung und aus den Zeiten in den Fahrplänen. Die Züge halten daher ungefähr an der
richtigen Stelle. Stimmen Sie die Zeiten für die echte Anlage auf der echten Anlage ab.

Beim Bearbeiten des Gleisplans können Sie auch die wirkliche Länge eines Abschnitts eintragen
(„Länge in cm“). Der Simulator verwendet dann diese Länge.

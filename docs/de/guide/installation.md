# Installation und Updates

Laden Sie das Paket für Ihr System aus der [neuesten
Veröffentlichung](https://github.com/hradlo-app/hradlo/releases/latest) herunter.

| System | Paket | Erster Start |
|---|---|---|
| Windows 10 und 11 (64 Bit) | `Hradlo-Setup.exe` | Starten Sie das Installationsprogramm. Es braucht keinen Administrator. Erscheint „Der Computer wurde durch Windows geschützt“, klicken Sie auf „Weitere Informationen“ und dann auf „Trotzdem ausführen“. |
| macOS 11 und neuer | `Hradlo.dmg` | Öffnen Sie die Datei. Ziehen Sie Hradlo in die Programme. macOS blockiert den ersten Start. Öffnen Sie die Systemeinstellungen, Datenschutz & Sicherheit. Klicken Sie auf „Dennoch öffnen“. |
| Ubuntu 22.04, Debian 12 und neuer (x86-64) | `hradlo-linux-amd64.deb` | Führen Sie `sudo apt install ./hradlo-linux-amd64.deb` aus. Starten Sie Hradlo dann aus dem Menü. |
| Ubuntu 22.04, Debian 12 und neuer (ARM, 64 Bit, auch Raspberry Pi) | `hradlo-linux-arm64.deb` | Führen Sie `sudo apt install ./hradlo-linux-arm64.deb` aus. Starten Sie Hradlo dann aus dem Menü. |
| Anderes Linux (x86-64) | `hradlo-linux-x86_64.tar.gz` | Installieren Sie GTK 3 und WebKitGTK 4.1. Entpacken Sie die Datei. Starten Sie `./hradlo/hradlo`. |
| Anderes Linux (ARM, 64 Bit) | `hradlo-linux-aarch64.tar.gz` | Installieren Sie GTK 3 und WebKitGTK 4.1. Entpacken Sie die Datei. Starten Sie `./hradlo/hradlo`. |

Die Systeme warnen, weil die Pakete kein kostenpflichtiges Zertifikat haben. Lassen Sie den Ordner
`decoders` neben dem Programm. Er enthält den Katalog der Decoder.

Unter Windows braucht Hradlo für sein Fenster WebView2 von Microsoft. Fehlt es, ergänzt es das
Installationsprogramm aus dem Internet. Schließt sich das Fenster gleich nach dem Start oder bleibt es
leer, installieren Sie [WebView2](https://developer.microsoft.com/microsoft-edge/webview2/) selbst.

## Updates

Nach dem Start fragt Hradlo GitHub nach der neuesten Veröffentlichung. Gibt es eine neuere Version,
zeigt der Startbildschirm die Neuerungen und „Installieren und neu starten“. Er zeigt auch die
Änderungen der übersprungenen Versionen. Nach Ihrem Klick führt Hradlo diese Schritte aus:

1. Es lädt das Paket herunter.
2. Es vergleicht das Paket mit der Prüfsumme von GitHub.
3. Es ersetzt die Anwendung und startet neu.

Ihre Profile ändern sich nicht. Ohne Ihren Klick installiert Hradlo nichts. Bei geöffneter
Bedienoberfläche installiert es auch nichts, daher kann während eines Updates kein Zug fahren. Ohne
Internetverbindung geschieht nichts.

![Der Startbildschirm bietet eine neue Version an](../../images/de/update.webp)

In diesen Fällen kann Hradlo sich nicht selbst ersetzen:

- Sie haben es aus dem Paket `.deb` installiert.
- Sie haben es aus dem Quelltext erstellt.
- Es liegt in einem Ordner, in den Sie nicht schreiben dürfen, zum Beispiel `C:\Program Files`.
- GitHub hat nur die Nummer der neuen Version mitgeteilt.

Der Startbildschirm öffnet dann nur die Seite der Veröffentlichung. Unter Windows brauchen die
Installation und die Updates keinen Administrator.

Die Anfrage an GitHub enthält keine Daten über Sie oder Ihre Anlage. Klicken Sie zum Ausschalten auf
dem Startbildschirm auf „Einstellungen…“. Entfernen Sie dann das Häkchen bei „Nach dem Start nach
einer neuen Version suchen“.

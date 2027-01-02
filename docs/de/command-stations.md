# Zentralen

Wählen Sie die Art und die Adresse der Zentrale auf dem Startbildschirm. Die Spalte `--system` ist
für die
[Kommandozeile](https://hradlo-app.github.io/hradlo/development.html#running-from-the-source).

| `--system` | Zentrale | Adresse | Nummer eines Melders im Gleisplan |
|---|---|---|---|
| `loconet` | LocoNet über das Netz, LbServer | Rechner, Port 5550 | LocoNet-Melder |
| `loconet-tcp` | LocoNet über das Netz, binär | Rechner, Port 5550 | LocoNet-Melder |
| `loconet-usb` | LocoBuffer, PR3, PR4, DCS 52/210+/240 | serieller Anschluss | LocoNet-Melder |
| `z21` | Roco und Fleischmann Z21, andere mit demselben Protokoll (DR5000, YaMoRC) | Rechner, Port 21105 | R-Bus-Eingang (Modul 1 = 1–8, Modul 2 = 9–16) oder LocoNet-Melder |
| `xpressnet` | Lenz 23151 über das Netz | Rechner, Port 5550 | Moduladresse × 8 + Eingang |
| `xpressnet-usb` | Lenz LI-USB, 23151, LI101F | serieller Anschluss | Moduladresse × 8 + Eingang |
| `dcc-ex` | DCC-EX und DCC++ über das Netz | Rechner, Port 2560 | in DCC-EX eingestellter Melder |
| `dcc-ex-usb` | DCC-EX und DCC++ über USB | serieller Anschluss | in DCC-EX eingestellter Melder |
| `nce` | NCE Power Pro, Power Cab, USB-Interface | serieller Anschluss | (AIU-Nummer − 1) × 16 + Eingang |
| `ecos` | ESU ECoS, Märklin Central Station 1 | Rechner, Port 15471 | (S88-Modul − 1) × 16 + Eingang |
| `marklin` | Märklin Central Station 2 und 3 | Rechner, Port 15731 | S88-Kontakt in der Zentrale |

**Auf einer echten Anlage haben wir nur `loconet` erprobt.** Der Versuch umfasste Weichen, Signale,
Züge, den Automatikbetrieb und eine Lok auf dem Programmiergleis. Die anderen Systeme haben wir nur
mit Nachbildungen erprobt. Ein Anwender meldet, dass `xpressnet` mit einer Lenz-Zentrale auf einer
kleinen Testanlage mit drei Abschnitten funktioniert.

Nach dem Verbinden:

1. Vergleichen Sie die Abschnitte in der Bedienoberfläche mit der Anlage.
2. Probieren Sie eine Weiche und eine Lok.
3. Starten Sie erst dann die Züge.

Stellen sich alle Weichen auf die falsche Seite, öffnen Sie das Bearbeiten des Gleisplans. Haken Sie
„Gerade und abzweigend für alle Weichen und Signale vertauschen“ an. Nicht alle Hersteller verwenden
denselben Ausgang für gerade. LocoNet braucht diese Einstellung nicht. Für eine einzelne Weiche
siehe [Gleisplan](guide/layout-plan.md).

Sie können die Funktionen F9 bis F28 mit allen Systemen verwenden. Wir haben sie nur im Simulator
erprobt. XpressNet-Zentralen brauchen für F13 bis F28 die Version 3.6. Manche ältere NCE-Zentralen
haben diese Funktionen auch nicht.

Zentralen von NCE und Märklin melden den Zustand der Gleisspannung nicht. Schalten Sie die Spannung
einmal mit der Schaltfläche in der Kopfzeile ein. Bis dahin kennt Hradlo den Zustand nicht. NCE hat
keinen Befehl, der alle Züge anhält. Stop schaltet dort daher die Gleisspannung aus.

Mit einer Märklin Central Station 2 oder 3 steuert Hradlo Loks mit DCC, Motorola und mfx. Es kann
auch die Lokliste aus der Zentrale lesen, siehe [Loks](guide/locomotives.md). Loks mit Selectrix
unterstützt Hradlo nicht. All das haben wir nur mit einer Nachbildung erprobt.

Haben die Weichen und Signale Motorola-Decoder, öffnen Sie das Bearbeiten des Gleisplans. Haken Sie
„Weichen und Signale haben Motorola-Decoder“ an. Ohne das Häkchen sendet Hradlo DCC-Befehle.

An DCC-EX sendet Hradlo jede Minute der Modellzeit diese Zeit. DCC-EX gibt sie dann an die
verbundenen Fahrregler und an die Decoder auf dem Gleis weiter. Das ursprüngliche DCC++ hat weder
diese Funktion noch eigene Drehscheiben. Die Drehscheiben beschreibt
[Gleisplan](guide/layout-plan.md). Die Modellzeit und die Drehscheiben haben wir nur mit einer
Nachbildung von DCC-EX erprobt.

Andere Systeme, zum Beispiel SPROG, CBUS (MERG), C/MRI, OpenLCB, EasyDCC, TAMS und Zimo, unterstützt
Hradlo nicht. Es unterstützt auch nicht mehrere Verbindungen gleichzeitig.

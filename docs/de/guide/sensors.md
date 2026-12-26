# Besetztmelder

Nach dem Verbinden fragt Hradlo die Melder am LocoNet nacheinander nach ihrem Zustand. Das dauert
zwei bis einige zehn Sekunden. In dieser Zeit ist der Gleisplan grau, weil Hradlo den Zustand der
Anlage nicht kennt. Eine Meldung über dem Gleisplan zeigt, wie viele Melder geantwortet haben und
welche fehlen.

Hradlo fragt erneut, bis alle Melder des Gleisplans antworten. Antwortet ein Melder nicht, sehen Sie
ihn in einer Leiste über dem Gleisplan und in den Meldungen. Ist der Zustand eines Abschnitts
unbekannt, behandelt Hradlo ihn als besetzt. Keine Fahrstraße führt dorthin, und seine Weichen
bewegen sich erst nach Ihrer Bestätigung.

Manche Melder antworten nur für besetzte Abschnitte. Sie melden alle Abschnitte nach der Nachricht,
die die Gleisspannung einschaltet. Das tun sie auch, wenn die Spannung schon eingeschaltet ist.
Hradlo sendet diese Nachricht daher sofort nach dem Verbinden an eine LocoNet-Zentrale.

Meldet nach dieser Nachricht kein Abschnitt frei, schaltet Hradlo die Gleisspannung 3 s lang aus und
dann wieder ein. Das geschieht einmal nach jedem Verbinden und nur unter diesen Bedingungen:

- Kein bekannter Zug fährt.
- Keine Fahrstraße ist eingestellt.
- Der Automatikbetrieb läuft nicht.

Ist die Spannung aus oder gab es einen Nothalt, schaltet Hradlo die Spannung nicht ein.

![Die Registerkarte Melder mit dem Zustand aller Abschnitte](../../images/de/sensors.webp)

# Regeln

Eine Regel bestimmt, was die Anlage von selbst tut. Zum Beispiel geht ein Licht an, wenn ein Zug
kommt, eine Lok hupt vor einem Tunnel, oder eine Schaltfläche stellt mehrere Weichen. Klicken Sie
auf der Registerkarte „Regeln“ auf „Hinzufügen“, um eine Regel anzulegen. Eine Regel hat zwei Teile.

![Die Registerkarte Regeln mit zwei Regeln](../../images/de/rules.webp)

**Wann** bestimmt, was die Regel startet:

- nur die Schaltfläche „Ausführen“ in der Liste
- ein Zug fährt in einen Abschnitt ein oder verlässt ihn
- eine Weiche bewegt sich in die gewählte Stellung
- eine [Modellzeit](automatic-operation.md#abfahrten-nach-der-uhr)

Eine Regel für einen Abschnitt kann nur für einen Zug gelten. Hradlo erkennt nur die Züge, die es
selbst fährt. Besetzt etwas anderes den Abschnitt, starten die Regeln für „beliebig“. Regeln für
Abschnitte und Weichen können für einen Teil des Tages gelten, zum Beispiel von 18:00 bis 6:00.

**Dann** enthält die Schritte der Regel. Hradlo führt sie nacheinander aus:

- ein Licht ein- oder ausschalten
- eine Weiche stellen
- eine Funktion einer Lok ein- oder ausschalten
- warten
- eine Meldung zeigen

Eine Funktion kann zu dem Zug gehören, der die Regel gestartet hat.

![Eine Regel: Fährt abends ein Zug in den Bahnhof ein, geht das Licht an und die Lok hupt](../../images/de/rule.webp)

Die Liste zeigt die Regeln, die gerade laufen. „Ausschalten“ behält eine Regel, aber die Regel
startet nicht mehr von selbst. Mit ihrer Schaltfläche können Sie sie weiter starten.

## Was Regeln nicht können

- Eine Regel setzt nie einen Zug in Bewegung.
- Eine Regel stellt eine Weiche unter denselben Bedingungen wie die Bedienoberfläche. Würde diese
  Sie fragen, zum Beispiel in einem besetzten Abschnitt, endet die Regel mit einer Meldung.
- Stellt eine Regel eine Weiche, startet das keine andere Regel.
- „Alle Züge anhalten“ und eine unterbrochene Verbindung beenden alle Regeln.

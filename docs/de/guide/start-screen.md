# Startbildschirm

Wählen Sie ein Profil. Wählen Sie dann eine der beiden Betriebsarten:

- **Simulator** bewegt simulierte Züge auf dem Gleisplan des Profils. Er braucht keine Zentrale.
- **Anlage steuern** verbindet sich mit der Zentrale. Nur ein Programm darf die Anlage steuern.
  Beenden Sie zuerst alle anderen. Nach dem Verbinden bewegt sich nichts, bis Sie einen Befehl
  geben.

![Der Startbildschirm mit Profil, Simulator und echter Anlage](../../images/de/start.webp)

Steuert schon ein anderes Hradlo die Anlage am selben LocoNet, zeigt das zweite Hradlo die Anlage
nur an. Sie können darin keine Befehle geben, und auch Stop funktioniert darin nicht. Das ändert
sich nicht, wenn Sie das erste Hradlo beenden. Verbinden Sie sich neu, um die Anlage zu steuern.

Das zweite Hradlo erkennt diese Programme und Systeme nicht:

- andere Programme als Hradlo
- Hradlo bis Version 0.2.8
- Zentralen ohne LocoNet

Wollen Sie die Anlage von mehreren Computern steuern, starten Sie Hradlo nur auf einem davon. Öffnen
Sie auf den anderen Computern seine Bedienoberfläche im Browser. Siehe „Steuerung von weiteren
Geräten erlauben“ weiter unten.

Die Zentrale des Profils steht über „Anlage steuern“. Ihre Art und Adresse zeigt die Schaltfläche
„Ändern…“. In diesen Fällen zeigt Hradlo sie von selbst:

- Die Adresse fehlt.
- Hradlo findet den USB-Anschluss nicht.
- Die Verbindung gelingt nicht.

![Auswahl der Zentrale und ihre Adresse](../../images/de/station.webp)

„Einstellungen…“ enthält:

- **Steuerung von weiteren Geräten erlauben**: Weitere Geräte in Ihrem Netz können die
  Bedienoberfläche unter der Adresse öffnen, die Sie dort sehen. Die Einstellung gilt ab dem
  nächsten Start des Simulators oder der Steuerung. Sie bleibt an, bis Sie sie ausschalten.
- **Nach dem Start nach einer neuen Version suchen**: Siehe [Installation und
  Updates](installation.md).

![Einstellungen mit Adresse und Code für weitere Geräte](../../images/de/devices.webp)

So verbinden Sie ein Gerät:

1. Öffnen Sie die Adresse im Browser des Geräts.
2. Geben Sie den sechsstelligen Code ein. Hradlo zeigt ihn in den Einstellungen und in der
   Bedienoberfläche unter „Weitere Geräte“.

Sie können auch die Kamera des Geräts auf den QR-Code richten. Der QR-Code enthält die Adresse und
den Code.

Hradlo zeigt den Code nur auf seinem eigenen Computer. Jedes Gerät braucht den Code nur einmal. Nach
jedem Start von Hradlo ist der Code ein anderer, aber die Geräte bleiben angemeldet. Nach fünf
falschen Codes nimmt Hradlo eine Minute lang keinen Code an. Sollen alle Geräte einen neuen Code
eingeben, klicken Sie unter „Weitere Geräte“ auf „Alle Geräte abmelden“.

Die Verbindung ist nicht verschlüsselt. Verwenden Sie sie nur in einem Netz, dem Sie vertrauen.
Öffnen Sie sie nicht zum Internet.

Drücken Sie in der Bedienoberfläche Esc, um zum Startbildschirm zurückzukehren. Sie können auch auf
„Mehr“ und dann auf „Startbildschirm“ klicken. Hradlo fragt Sie zuerst. Dann hält es alle Züge an
und löst alle Fahrstraßen auf. Dasselbe geschieht, wenn Sie Hradlo beenden.

In diesen Fällen wirkt Esc anders:

- Während Sie das Ziel einer Fahrstraße wählen, bricht Esc die Auswahl ab.
- Während Sie beim Bearbeiten des Gleisplans ein Gleis zeichnen, verwirft Esc dieses Gleis.
- Während ein Fahrplan offen ist, schließt Esc ihn.

Nach dem Start zeigt Hradlo drei Sekunden lang sein Logo. Eine Taste oder ein Klick überspringt es.
Ist Ihr System auf reduzierte Bewegung eingestellt, zeigt Hradlo das Logo nicht.

## Sprache

Hradlo wählt seine Sprache nach den Sprachen Ihres Systems:

- Tschechisch, wenn Tschechisch dazugehört
- Deutsch, wenn Deutsch vor Englisch steht
- Englisch in allen anderen Fällen

Sie können die Sprache auf dem Startbildschirm und in der Bedienoberfläche unter „Mehr“ ändern. Die
Änderung gilt für alle offenen Seiten. Hradlo merkt sie sich. Die Namen in Ihrem Gleisplan übersetzt
Hradlo nicht. Einstellungen, die nur ein einzelnes Decodermodell hat, behalten im Deutschen ihre
englischen Namen.

## Aussehen des Gleisplans

Der Gleisplan kann wie das Stellpult einer echten Bahn aussehen. Wählen Sie das Aussehen in der
Bedienoberfläche unter „Mehr“. Jedes Gerät hat sein eigenes Aussehen.

| Aussehen | Freies Gleis | Zugfahrstraße | Rangierfahrstraße | Besetzt | Flackernder Melder, gestörte Fahrstraße |
|---|---|---|---|---|---|
| JOP (Tschechien) | weiß | grün | grün | rot | orange |
| Relaisstellpult | dunkel | weiß | weiß | rot | orange |
| ESTW (Deutschland) | gelb | grün | blau | rot | rosa |
| IECC (Großbritannien) | grau | weiß | weiß | rot | orange |

![Aussehen JOP](../../images/de/jop.webp)
![Aussehen Relaisstellpult](../../images/de/desk.webp)
![Aussehen ESTW](../../images/de/estw.webp)
![Aussehen IECC](../../images/de/iecc.webp)

Erlaubt ein Signal die Fahrt, ist es in jedem Aussehen grün. Zeigt es Halt, ist es im JOP und auf
dem Relaisstellpult weiß. In den beiden anderen ist es rot.

Auf dem Relaisstellpult ist ein Signal eine Taste im Gleis. Lampen und Name stehen neben dem Gleis,
in Fahrtrichtung rechts. Ein Signal hat diese Lampen:

- eine weiße Lampe für Rangieren
- Grün und Weiß, wenn das Signal auch Rangieren erlaubt (auf Halt dunkel)
- Grün, Rot, Gelb und Weiß bei allen anderen Signalen

Gelb zusammen mit Grün bedeutet eine Einschränkung. Den genauen Signalbegriff zeigt die
Registerkarte „Signale“.

## Töne

Ein kurzer Ton meldet, dass sich eine Weiche, ein Signal oder eine Drehscheibe bewegt hat. Zwei Töne
melden die Störung eines Zuges oder eine unterbrochene Verbindung. Schalten Sie die Töne unter
„Mehr“ mit „Töne“ aus. Jedes Gerät hat seine eigene Einstellung. Ein Browser spielt Töne erst nach
Ihrem ersten Klick auf die Seite ab.

## Fenster

Das Fenster öffnet sich in derselben Größe wie zuvor. Das gilt auch für ein maximiertes Fenster und
für Vollbild.

# Train routes

To set a train route:

1. Click the track where the train stands, or the signal in front of the train.
2. Click one of the highlighted tracks.
3. If Hradlo asks for the direction, select it.

Hradlo moves the switches, locks the route and clears the signal. Behind the train, it releases the
route section by section. A section is free only after 4 s without a train, because trains lose
contact for short moments.

![The selected track of a train and the highlighted tracks to which you can set a route](../images/en/route.webp)

If the destination track is occupied, Hradlo asks you first. Then it sets the route, but the signal
stays at stop. When the track is free, the signal clears automatically.

To let a train onto the occupied track, use the call-on aspect (přivolávací návěst). The signal must have
a command for it.

1. Click the signal at the start of the set route.
2. Click "Call-on aspect".
3. Confirm the command.

The driver then goes on sight. Hradlo does not stop a train that you drive by hand in front of the
vehicles on the track.

While a route is set, the red color shows only the tracks on the way of the train. Without a route,
the full occupied section is red.

### Routes that wait

If Hradlo cannot set a route now, it tells you the reason. Click "Wait for it" to put the route into
the queue. Hradlo sets it as soon as it is possible. A bar above the plan shows the waiting routes and the
reason for each of them. To remove a route from the queue, click the cross next to it.

The waiting routes get no priority over automatic trains. "Stop all trains" removes all of them from the
queue. Hradlo also does this when the track power goes off or the connection is lost.

## The table of train routes

Hradlo finds all possible routes in the plan. You do not have to enter them. In the table you see all
of them, and you can refuse a route that you do not want:

1. Click the three dots ("More") and then "Edit plan".
2. Click "Train routes".
3. Click the name of a destination. Hradlo shows the route on the plan.
4. Clear the box of a route that must not be used.
5. Click "Save plan".

Hradlo does not set a refused route, also not for automatic trains. The table also shows
the routes over tracks that you drew just now. You can save the plan only when no route is set and no
train is in automatic operation.

If you want to approve each route, tick "Use only approved routes". A route that appears after a change
of the plan then waits for your approval. "Check of the plan" tells you about it.

![The table of train routes. The selected route has two conditions: a switch and a track](../images/en/routes.webp)

### Conditions of a route

A route can need more than its own tracks and switches. To add a condition:

1. Click the destination of the route in the table. The route and its conditions show on the plan.
2. Click "Switch or track" with the plus.
3. Click a switch or a track on the plan, or select it from the list.
4. Select the state that the route needs.

To remove a condition, click the cross next to it. The states are:

- **Straight** or **Diverging** for a switch: Hradlo moves this switch too, and locks it with the
  route. Use it for a switch beside the route, from which a different train could come from the side.
- **Free** for a track: the route can be set only when this track is free. No other route can go there
  until the route is released. If the track becomes occupied before the train goes, the signal goes to stop.
- **Occupied** for a track: the route can be set only when a train is there.

If the plan has a line with a consent, you can also tick "The line must have the consent before". The
route can then be set only when the line is already open for its direction. Without this condition, the
route turns the line by itself. Refer to [Consent of a line](#consent-of-a-line).

## Notes and closures

You can attach a note to a track or to a switch:

1. Right-click the track or the switch on the plan.
2. Enter a text.
3. To close the track, tick "Close the track, no train route can lead there".
4. Click "Save".

If you select the track first, you can also click "Note…" in the bar.

In the JOP look, a track with a note has a turquoise background, and a closed track a brown one. The other
looks show a yellow tag for a note and a yellow cross for a closure. In the IECC, a closed track has blue
edges instead of the cross. If a route leads over a track
with a note, Hradlo shows you the note and asks you first. No route leads to a closed track, also not for
automatic trains. A train that stands there can leave.

If you close a switch, it stays in its position and nobody can move it. Hradlo then sets only routes that
need this position. Notes and closures stay after you close the program. To remove one, open
it again and click "Remove".

## Consent of a line

A line with one track can have a consent. The line is then open for one direction only. A train can
leave a station only in this direction.

1. In the editor of the plan, click "+ Arrow". Then click the line near the entry signal.
2. Select the arrow and tick "The line has a consent".

When you set a route for the other direction, Hradlo turns the line. The full line must be free for
that. To turn the line without a route, click the arrow.

The arrow is gray when the line is free, and blue when a route or a train is there. Next to the arrow you see the automatic
train on the line. If the train has a departure by the clock, you also see its time. When the train leaves
late, the planned time is gray and the real time is yellow.

A line with an [automatic block](#automatic-block) for both directions has its consent without an arrow.

## Shunting

With shunting, a train goes to a different track of the same station. It does not go around the
layout.

1. Click the track where the train stands, or the signal in front of the train.
2. Click "Shunting".
3. Click the highlighted section behind the switches.
4. Drive the train into this section until all of it is behind the switches.
5. Change the direction of the train.
6. Set a train route to the new track.

The signal shows "shunting permitted". The section after the highlighted section must also be free,
because the train can stop too late. The button "Shunting" is only available where shunting
is possible.

"Send…" does all these steps automatically. Refer to
[Automatic operation](automatic-operation.md#sending-a-train-to-a-track).

With "Send…", the train first goes on until the whole section with the switches is free. In automatic
operation, Hradlo notes how long each locomotive needs for a section. After two rides through the
section at the station speed, the train stops as soon as it is behind the switches. One shunting there
and back is two such rides. This is an estimate with a reserve. If a locomotive is much slower than
usual, clean its wheels before shunting.

## Trains without signals

Trains go without signals too. If the plan has no signals, Hradlo uses only the sensors. A train can
stop on each track that has a sensor. It does not stop in a short section with switches.

"Send…", timetables and routes that you set by hand work without signals.

When you add signals to such a plan, trains can still stop on a track without a signal. You can change
this, so that routes start and end only at signals:

1. Draw signals at all tracks where trains stop.
2. Select nothing in the editor of the plan.
3. Clear "Trains may also stop on a track without a signal".

In the example and in plans with signals from version 0.2.24 and older, this choice is off.

## Signals

The signal at the start of a route automatically shows the correct aspect. In the signalling
system of ČSD and SŽ it is:

| The next signal | Straight | Over a diverging switch |
|---|---|---|
| allows driving | clear (volno) | speed 40 and clear |
| allows 40 km/h | expect 40 (očekávej 40) | speed 40 and expect 40 |
| shows stop, or the track ends | caution (výstraha) | speed 40 and caution |

In the editor of the plan, each switch has the setting "Speed over the diverging leg, for the signals".
You can set 30 to 160 km/h. The lowest speed of the diverging switches on the route is the speed on the
signal. The signal before it then shows this speed in advance, for example expect 80. This setting
changes only the aspects. It does not change the speed of trains.

The aspect depends on the next signal. It changes when you set a route behind the next signal, or
when a train passes the next signal. Routes from shunting signals and routes to sidings (dashed
tracks) show "shunting permitted". When the train enters the route, the signal goes to stop.

To see the aspect of a signal and its lamps, click the signal. If there is no route, you can also
set an aspect by hand, for example to test the real signal. The list shows all aspects. You cannot
select an aspect that has no command. Hradlo never selects these aspects by itself, you can set them only
by hand:

- call-on (přivolávací návěst)
- ride on sight (jízda podle rozhledových poměrů)
- train ride permitted (jízda vlaku dovolena)

In the editor of the plan, each signal has a table with a command for each aspect. A command is an
address and a position. The table has only the speeds that the
switches of the plan use. Enter only the aspects that the signal can show. If an aspect has no
command, the signal shows the nearest stricter aspect. A simple signal with red and green shows
green. A signal without addresses changes only on the plan and can show all aspects.

If the next signal is nearer than the braking distance, tick "The next signal is nearer than the braking
distance". The signal then repeats the warning, for example repeated caution (opakovaná výstraha). The
signal before it already shows caution.

### Automatic block

On a long line, signals can divide the track into sections. Several trains can then follow each other. On
the real railway, such signals work by themselves. To set up a signal like that:

1. In the editor of the plan, select the signal at the end of the section.
2. In "Kind", select "Automatic block signal".

If the next section is free, the signal clears by itself, also without a train. If the section is
occupied, the signal shows stop. The signal always warns about the next signal. The signal also shows
stop when Hradlo holds a train in front of it.
A signal at stop by hand waits until you click "Give back to the block". Trains of the automatic operation
still go only by locked routes. If a switch follows, the signal clears only for a set route.

The picture has a white mast, as the rule book D1 says (article 728). In this rule book, article 2424
describes how such signals work.

A line can have such signals for both directions. Then the line is open for one direction only, and the
signals of the other direction show stop. This is the consent of the line from article 2429. When you set
a route for the other direction, Hradlo turns the line. The full line must be free for that. To turn the
line without a route:

1. Click a signal of the closed direction.
2. Click "Turn the line".

An arrow beside the line shows the open direction. If you draw signals for both directions, you can not
shunt by hand from the station to this line. "Send…" can still do it with a locomotive that Hradlo knows
from two rides through the section.

### Decoders with several addresses

Some decoders put an aspect together from the positions of 2 to 5 addresses, for example ARD-SCOM-MX. Set
such a signal like this:

1. In the editor of the plan, select the signal.
2. Tick "The decoder puts an aspect together from several addresses".
3. Enter the addresses, for example `200-202` or `200, 202, 204`. The first one is the lowest address.
4. For each aspect, choose the combination from the table of the decoder.

Each combination has a number and the positions of its addresses. The sign + is straight, − is diverging. In
the number, the first address counts 1, the next ones 2, 4, 8 and 16.

If the signal shows wrong aspects, the decoder can have the positions the other way round. Then click "Swap +
and −".

Hradlo sends the commands for all the addresses one after another. Set the decoder to wait for all of them
before it changes the aspect. A distant signal has the same settings.

## Distant signals

A distant signal (předvěst) shows in advance the aspect of the next main signal on the track. Trains do
not stop at it. To add a distant signal:

1. In the editor of the plan, click "+ Distant signal". Then click the track in front of the main signal.
2. If the distant signal is for trains going left, press the key `R`.
3. If it is a second distant signal near the main signal, tick "Repeats another distant signal".
4. If the distant signal has a decoder, enter the commands for its aspects.

If you leave the table empty, the distant signal changes only on the plan. A switch that divides the
track must not be between a distant signal and its main signal. The check of the plan shows a distant
signal that has no main signal.

The departure signal of the previous station gives no warning about a main signal that has a distant
signal. If you do not want to draw the distant signal, tick "Has a distant signal" for the main signal.

If a signal has a command for speed 60, expect 60 or call-on, version 0.2.11 and older cannot open
the plan.

Version 0.2.30 and older cannot open the plan if a signal has a command for one of these aspects:

- a speed other than 40 and 60
- a repeated aspect
- ride on sight or train ride permitted

These versions also cannot open a plan in which an aspect has several addresses. They ignore the signalling system.

## Signalling systems

A new plan has the signalling system "ČSD, SŽ and ŽSR, since 1962". To change it:

1. Open the editor of the plan.
2. Select nothing.
3. Choose the system in the list "Signalling system".
4. Select each signal and enter the commands for its aspects.

The list has these systems:

| System | Speeds at the signal | What it announces |
|---|---|---|
| ČSD, SŽ and ŽSR, since 1962 | 30 to 160 km/h | stop and 40 to 160 km/h |
| ČSD, 1954 to 1962 | 40, 60 and 80 km/h | stop and 40, 60 or 80 km/h |
| ČSD and SŽ, mechanical signals | 40 km/h | stop |
| DB, H/V signals | 30 to 160 km/h | stop and 30 to 160 km/h |
| DB, Ks signals | 30 to 160 km/h | stop and 30 to 160 km/h |
| DR, Hl signals | 40, 60 and 100 km/h | stop, 40 or 60 km/h together, 100 km/h |
| ÖBB | 30 to 160 km/h | stop and 30 to 160 km/h |
| PKP | 40, 60 and 100 km/h | stop, 40 or 60 km/h together, 100 km/h |

For a speed that a system does not have, Hradlo uses its nearest lower speed. A lower speed than 40 shows as 40
if the system does not have it.

The change does not move anything on the plan. Tracks, routes and timetables stay the same. Hradlo keeps the
commands for aspects that both systems have. It also keeps the other commands, but it does not use them.
When you return to the first system, they are there again.

The table of a signal always has the aspects of the chosen system. Set the decoder to the same system. Then
enter the address and the position that the decoder has for each aspect.

The table shows the name from the rule book beside each aspect, for example Hl 10, Ks 2, Vr 0 or S5.

You can set call-on and ride on sight only by hand. Not all systems have ride on sight.

Only the light signals of ČSD, SŽ and ŽSR have repeated aspects. In the other systems, tick "The next signal is
nearer than the braking distance" too. The signal before then also warns.

### Main and distant signals on one mast

In the systems H/V and ÖBB, main and distant signals are separate, also when they are on one mast. Each of them has
its own commands:

1. Select the main signal.
2. Enter the commands for its aspects. They say only the speed at this signal.
3. Tick "Has a distant signal for the next one on its mast".
4. In the second table, enter the commands for the distant signal.

When the main signal shows stop, the distant signal on its mast is dark. Hradlo sends no command for this. Set the
decoder to do it.

A main signal without this distant signal does not announce the next signal. Then draw a distant signal in front of
the next main signal.

### Aspects of Hl and PKP

The row is the speed at the signal, the column is the speed at the next signal. The first name is for Hl, the
second one for PKP:

| Speed | Full speed | 100 km/h | 40 or 60 km/h | Stop |
|---|---|---|---|---|
| Full speed | Hl 1, S2 | Hl 4, S3 | Hl 7, S4 | Hl 10, S5 |
| 100 km/h | Hl 2, S6 | Hl 5, S7 | Hl 8, S8 | Hl 11, S9 |
| 60 km/h | Hl 3b, S10a | Hl 6b, S11a | Hl 9b, S12a | Hl 12b, S13a |
| 40 km/h | Hl 3a, S10 | Hl 6a, S11 | Hl 9a, S12 | Hl 12a, S13 |

### Older signals of ČSD

Mechanical signals show the speed 40 with two arms. A yellow arm warns about a signal at stop. They have no aspect
for shunting.

The light signals from 1954 to 1962 show two yellow lamps (vjezd odbočkou) for the speed 40. They do not say what
the next signal shows. Two green lamps (průjezd odbočkou) mean the speed 60 or 80 and clear after that.

## Rule books

The aspects and their lamps follow these rule books:

- ČSD, SŽ and ŽSR since 1962 and mechanical signals: [SŽDC D1](https://profesis.ckait.cz/wp-content/uploads/2020/07/szdc-d1.pdf), the traffic and signalling rule book, with changes 1 to 4 (2018)
- The same system in Slovakia: [ŽSR Z 1](https://www.zsr.sk/dopravcovia/legislativa/legislativa/_/attachment/inline/41f0f5dd-77fd-4649-b179-d22c16539172:0e2a5bdc51350a66f4740f87107508528a561a77/zsr-z-1.pdf) (2011). Its lamps for 40 to 100 km/h are the same
- H/V, Ks and Hl: [Richtlinie 301](https://www.dbinfrago.com/resource/blob/13699534/f8aa2f00d7c281a066d7846bbeb1e41a/Ril-301-INB-2027-data.pdf) of DB InfraGO, the signal book. Modules 301.0101 and 301.0201 (H/V), 301.0102 (Ks) and 301.0103 (Hl, from DV 301)
- ÖBB: [Eisenbahnbau- und -betriebsverordnung](https://www.ris.bka.gv.at/Dokumente/BgblAuth/BGBLA_2014_II_156/BGBLA_2014_II_156.pdf), Annex 5 (BGBl. II No. 156/2014)
- PKP: instruction Ie-1 of PKP PLK. The source was [PKM-03](https://www.pkm-sa.pl/wp-content/uploads/2025/06/PKM-03-20250618.pdf) (2025), an instruction of another railway with the same signals
- ČSD from 1954 to 1962: rule book D1 of 1954. The source was a [description of its signals](https://vlaky.bestsite.cz/zeleznice/vyvoj-navestidel-csd-cast-iii-1946-1962-2-17.htm), not the rule book

The pictures of signals follow the drawings in these rule books. They show the order of the lamps, the boards on
the mast and the speed of the flashing. Only the Czech rule book gives this speed. The other systems flash at its slow
speed.

Hradlo is for model railways. It does not replace these rule books.
Hradlo is not connected with any railway company. The names of railways only identify the signalling systems.

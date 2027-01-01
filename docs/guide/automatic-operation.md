# Automatic operation

The list "Locomotives" is below the plan. It shows each locomotive with its speed, its state and its
buttons:

- "Control" opens the throttle of the locomotive next to the list. You can open more than one
  throttle.
- "Send…" sends the locomotive to a track one time.
- "Start timetable" starts the timetable of the locomotive.

These three buttons are always in the row. If a button is gray, you cannot use it now. The button
"…" contains more functions:

- "Timetable" changes the timetable or makes a new one.
- "Edit the locomotive" opens the settings of the locomotive. A double-click on the row does the
  same.
- "Functions" is available while the train runs automatically.

![The list of locomotives with their buttons and a throttle](../images/en/locomotives.webp)

A locomotive can have an icon. The list and the throttle show this icon. Without an icon, the list shows
a gray locomotive. To select it, open the
settings of the locomotive and click "Icon". There are 26 kinds of vehicles. An icon shows the kind
of vehicle, not the exact model. You can change its two colors at any time.

To start a train, put it on its home track and click "Start timetable". The train sets its own
routes and repeats its timetable. If you click "End timetable", the train completes its ride home.
The plan shows the names of the trains.

In sections with switches, a train keeps its station speed. When it leaves a station, it accelerates
5 seconds after it reaches the last of these sections. In the section before the next station, it
slows down.

You can also set the speed in one section:

1. In the editor of the plan, select the track.
2. Select the "Speed of automatic trains".

- **Line speed of the train**: The train accelerates here. This is the usual setting.
- **Line speed with a limit**: The train does not go faster than the speed in "At most (km/h)". This is
  the speed of the real train.
- **Station speed of the train**: The train does not accelerate here.

For a limit in km/h, Hradlo must know the [scale](layout-plan.md#scale-of-the-layout) and the
[measured speed](locomotives.md#measuring-the-speed) of the locomotive. Without them, the train keeps its
station speed in this section. A train never goes slower than its station speed, because its stopping
times depend on it. The setting does not apply to trains that you drive by hand.

If the section with the first switches of a station is long, a train can wait in it for the entry
signal:

1. In the editor of the plan, move the entry signal into this section, directly before the switch.
2. Fill in "At stop, trains halt after (s)" for the signal, for example 8.

The train then slows down only in this section. If the signal shows stop, the train halts after this
time. The time starts when the train enters the section. The train must stop before the switch, so
watch the first rides.

This time applies to all locomotives. A faster or slower locomotive can have its own time. In its
[stopping times](locomotives.md#speeds-and-stopping-times), add the track in front of the signal. Hradlo
then uses this time and not the time of the signal.

## Functions

"Functions" in the row of a running train shows its lights, sounds and other functions. You can use
them at any time during the ride. You can also select functions in the timetable. Hradlo turns these
on one time, when the train starts.

A locomotive has functions F0 to F28. Hradlo always shows F0 to F8, all functions with a name and
all functions that are on. To see the other functions, click "More". Enter the names in the
settings of the locomotive.

LocoNet does not report the state of F9 to F28. Thus Hradlo shows the last change since its start,
from Hradlo or from a different throttle. If a function above F8 has a name or is in a timetable,
version 0.2.6 and older cannot open the plan.

A locomotive can lose power for a moment, for example on a dirty track. It can then continue without
lights and sounds. Thus Hradlo sends all functions that are on to LocoNet again every 5 seconds. The
list of sent commands does not show this.

## Editing a timetable

To make a timetable, click the tracks where the train stops. Each stop has a waiting time. Each
track has a time from the entry to the stop. If a train stopped too early or too late, click "later"
or "sooner". Each click changes this time by half a second. If a train cannot do the timetable,
Hradlo tells you immediately.

The speeds and the stopping times belong to the [locomotive](locomotives.md#speeds-and-stopping-times).
If you change a stopping time in the timetable, Hradlo changes it in the locomotive.

For shunting in a timetable, add a stop behind the switches and set its waiting time to 0. The train
changes its direction there. If it changes its direction immediately behind a switch, the section
after this stop must be free.

The plan highlights the full ride. A small train shows the ride faster than in reality. While the
timetable is open, the plan does not show occupied tracks and set routes. They have no effect on the
timetable.

![A timetable being edited, the way of the train is highlighted on the plan](../images/en/timetable.webp)

## Sending a train to a track

You can send a train to a track one time, without a timetable:

1. Click "Send…" in the row of the locomotive.
2. Click the destination on the plan. Hradlo finds the way and highlights it. A small train shows
   the ride.
3. Click "Go". The real train sets its routes and stops at the destination.

![The way to the selected track before the train leaves](../images/en/send.webp)

- You can click more than one track. The train goes to the tracks in this sequence. The last track
  is the destination. To remove the last track, click it again.
- To stop the train on the way, tick "it stops here" for a track. Enter the number of seconds. After
  this time, the train continues automatically.
- If the train must change its direction, Hradlo adds a place for this. To use a different place,
  click it and tick "it changes direction here".
- For a different track of the same station, the train uses shunting. It goes behind the switches,
  changes its direction and comes back. To send the train around the layout, remove the tick from
  "shunt in the station, do not go around".
- If the shortest way goes around a return loop, the train uses the loop. It can then pass the same
  station throat two times. After the loop, the locomotive points in the opposite direction.
- Before its first ride, Hradlo does not know the direction of a locomotive. It tells you this. Make
  sure that the setting "locomotive forward" or "locomotive backward" is correct. Hradlo then
  remembers the direction, also after a return loop and after you close it. If you drive the
  locomotive away by hand, check the setting again.
- If possible, the way does not use occupied tracks. If something stands on the way, the train waits
  at the start until it can go all the way.
- If the train stopped too early or too late, change "stops in" for the next ride. Hradlo stores this
  time with the locomotive.

![Shunting: the train goes behind the switches and comes back to a different track](../images/en/shunting.webp)

The train stays at its destination. Hradlo keeps the track for this train until you do one of these:

- You send the train to a different track.
- You start its timetable on its home track.
- You click "Release sections", for example after you remove the train from the layout.

To cancel the ride before the train leaves, click "Cancel the ride". To stop the train on its way,
click "Take over". You then control the train by hand.

A sensor cannot tell if the end of a train is clear of a switch. Thus Hradlo never offers a way on
which a switch must move in the section that the train just passed.

## Waiting and faults

Trains wait for each other, so that they never block each other permanently. After a fault, the
train stops and its sections stay locked. These are examples of a fault:

- The train did not arrive.
- A different throttle moved a switch.

Examine the train. Then click "Release sections".

## Local operation of a station

You can be the dispatcher of a station while the other stations stay automatic. Then you set the
routes in this station. The trains go by themselves when their signal clears.

First tell Hradlo which tracks belong to the station:

1. In the editor of the plan, select the tracks of the station and its switches.
2. Fill in "Station". For tracks on the line, leave the field empty.
3. Save the plan.

A signal belongs to the station of the tracks around it. In the form of the signal, you can select a
different station.

To operate a station:

1. Next to the throttles, open the tab "Stations" and select the station.
2. Click "Local operation".
3. If a different station offers a train, click "Accept" or "Refuse". The train leaves only after
   you accept it.
4. To set the route of the train, click your entry signal on the plan and then the track.
5. To send the train to the next station, click "Offer".
6. When this station accepts it, click the departure signal on the plan and then the track of the line.

The row of the train shows the tracks from its timetable. You can set a route before the train comes
to the signal. You can also offer a train and set its departure before it stops. The train then stops
and waits for its departure as usual. If the train changes its direction in the station, wait until it
stops. A route in advance locks the line, thus other trains can wait longer.

If you do not want to accept each train, tick the station under "Accept trains automatically from".
The trains from this station then leave without a question, and you only set their routes. If a train
has no route, it stops at your entry signal. "Others" are trains from tracks without a station. You
can still refuse a train until it leaves. Hradlo keeps this setting until you close it.

An automatic station accepts a train when the line and one of its tracks are free. You
can also select a track that is not in the timetable. If the train cannot continue from this track by
its timetable, Hradlo refuses the route.

A train that waits for you does not block the other trains. You can refuse an accepted train until
it leaves. Hradlo continues to lock the routes and to monitor the sections. "Stop all trains" also
stops the trains in your station.

The row of a train shows its departure from your station by the timetable, and its delay. An estimated
time has the mark `~`. If the timetable has no departure by the clock, the row shows no time.

To end the local operation, click "Give back". After a restart of Hradlo, all stations are automatic.

## Departures by the clock

To open the clock of the layout, click "Model time" in the header. The clock shows the model time
and its speed, from 1× to 10× the real time. The initial speed
is 6×. You can also stop the clock. The model time stops
while automatic operation is paused or while the track power is off. Thus this does not delay the
trains.

![Settings of the model time](../images/en/clock.webp)

If you tick "Departure by the clock" for a stop, the stop has a departure time. The train waits for
this time. A late train leaves as soon as possible, and Hradlo shows its delay. The timetable
repeats regularly, for example every 60 minutes. A departure at 6:20 is then also a departure at
7:20 and 8:20. At a stop without a departure time, the train waits for its number of seconds.

The departure board shows the next departures from one station. It shows the time, the train, the
destination, the track and the delay. To see it, click the tab "Departure board" next to
"Throttles". To open it in its own window, click the button with the arrow on the board. You can
also open this window from the clock.

The board shows the trains that have a minimum of one departure by the clock. It also shows their
other stops. For a stop without a departure time, Hradlo estimates the time from the last ride. An
estimated time has the mark `~`. If the train is in the station, its
row blinks for the last two minutes of the model time before the departure.

To open the board on a different device, turn on "Allow control from other devices". Then open the
address with `/board` at its end. The board only shows the departures. It does not replace an open
panel, see [Safeguards](safeguards.md).

![The departure board](../images/en/board.webp)

## Where the trains stood

While automatic trains run, Hradlo saves their positions. It also saves the track to which you sent a
train. After the next start, it shows you these positions together with the data from the sensors.
Then do these steps:

1. Compare the list with the layout.
2. Keep the tick only for trains that are really there.
3. Confirm the list.
4. If a train was on its way, click "Continue". Until then, automatic operation is paused.

The trains then continue from their positions. If you did not confirm a train, drive it to its home
track by hand.

Hradlo also remembers the direction of each locomotive. If a train on its home track points in the
wrong direction for its timetable, Hradlo asks you before the start.

The positions are next to the plan in `layout.trains.json`. The simulator has its own file,
`layout.simulated-trains.json`. It keeps its trains, switches and decoders in
`layout.simulator.json`. To put the simulated trains back on their home tracks, click "Return trains
home".

Hradlo also remembers the last positions of switches. The plan shows the last position until the
command station reports the switch. The tooltip then contains "the last known before closing".
Hradlo sends nothing to the command station because of this position. Before each train route, it
always sets the switch again.

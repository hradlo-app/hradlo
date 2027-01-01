# Layout plan

You edit tracks, switches, signals, labels and locomotives in the application. To open the editor of
the plan, click the three dots ("More") and then "Edit plan".

![Editor of the plan with a selected switch and its properties](../images/en/editor.webp)

If one switch moves to the wrong side, select it in the editor. Then tick "Wired the other way
round". For a signal, the editor shows a table of commands. Hradlo sends these commands without
changes.

## Tracks and switches in the editor

To draw a track:

1. Click "+ Track".
2. Click the plan point by point.
3. To complete the track, double-click its last point.
4. Click the first point of the next track, or press `Esc` to stop drawing.

The end of a track catches on the nearest leg of a switch or on the end of a different track. A ring
shows the place. To draw without this, hold the key `Alt`. If a track is nearly horizontal or
vertical, Hradlo makes it straight.

You can draw a station track with slanted ends as one track. To do this:

1. Click the leg of the first switch.
2. Click the two corners of the track. Hradlo puts them in the direction of the legs.
3. Double-click the leg of the second switch.

If the end of a track lies in the middle of a different track, Hradlo adds a switch there. To add a
switch by hand, click "+ Switch" and then click the plan. Draw a track to each leg of the switch. A
yellow ring marks a leg without a track. Hradlo cannot use a switch that has such a leg. You can
also put two switches directly next to each other. If their legs meet, Hradlo connects them.

A new switch divides the track under it into two parts. Both parts keep the number of the sensor. If
each part has its own sensor, enter the second number. Hradlo divides the length in cm as the parts
are drawn. Correct it if you know the real lengths.

To draw a crossover between two parallel tracks:

1. Draw the tracks 4 points of the grid apart.
2. Click "+ Switch" and then the first track.
3. Click "+ Switch" and then the second track, 2 points to the side.
4. Turn both switches with the key `R` until the diverging legs touch.
5. If both switches move together, enter the same address for both and click "Join them".

For a scissors crossing, add two more switches in the opposite direction. The list of switches shows
such switches as one, with one icon. If each switch has its own command, keep the different addresses.

Some switches have no drive, and a train coming from behind moves their blades. Select such a switch and tick
"Without a drive, a train coming from behind moves it". Hradlo then sends no commands to it. It sets a
route over this switch only from behind, never against the blades.

Tracks can cross. The editor refuses these things and tells you the reason:

- a track across a switch
- a track on a different track
- a crooked track between two fixed ends
- two switches at the same place
- a signal on a switch

If you move something to such a place, Hradlo puts it back.

## Move a part of the plan

You can move many things together, for example a whole station:

1. Click the button with the corners of a square next to "Select and move".
2. Drag a rectangle over the station.
3. Drag one of the selected things to the new place.

You can also hold the key `Shift` and drag the rectangle. To add one thing to the selection or remove
it, hold `Shift` and click it. The key `Delete` deletes the selection.

The tracks that lead out of the selection stay connected. Hradlo extends them or makes a bend in
them. If there is no room for the bend, Hradlo puts the selection back. Then select a larger part or
move it to a different place. The routes and the timetables do not change.

If you put a signal near a track, Hradlo moves it exactly onto the track. The same applies when you
drag a signal or a switch. To drag without this, hold the key `Alt`.

To turn the selected switch, signal or track, press `R`. A signal then applies to the opposite
direction. A track turns by 90 degrees.

You can draw the plan first and enter the numbers of the sensors later. In the editor, Hradlo
highlights each track that has no sensor number.

The editor does not show which tracks are occupied. To see if a sensor number is correct, select the
track. Below the number, Hradlo shows if the track is occupied or free.

A switch takes the sensor of the track under it, also when you enter the number later. If this sensor
is occupied, Hradlo asks you before it moves the switch. You can change the tracks in the form of the
switch: remove one with the cross, or click "Track" with the plus and then a track on the plan.

## Check of the plan

Hradlo finds the mistakes that keep trains from riding. The number of mistakes is on the button "Check
of the plan". To repair the mistakes:

1. In the editor, click "Check of the plan".
2. Click a mistake. Hradlo shows its place on the plan.
3. If there is a button below the mistake, click it. For example, "Add a switch" adds the switch.
4. If there is no button, correct the plan by hand.

A mistake is, for example, a track without a sensor number or a switch that is turned incorrectly. If
a track has a free end, click "It is a dead end" or connect the end.

A switch must not have the sensor of the section where trains wait in front of it. Hradlo does not
move the switch while the end of the train reaches into the section before. Such a train would wait
forever. Thus, the check shows this switch. Correct it in one of these ways:

- If the switch belongs to the next section, select the track of that section for the switch.
- If the sensor agrees with the layout, set "At stop, trains halt after" for the signal. Enter so many
  seconds that the full train is in the section and stops before the switch.

## Scale of the layout

Hradlo uses the scale for speeds in km/h and for the real lengths in "Statistics". To set it:

1. In the editor, click an empty place on the plan.
2. Select the "Scale of the layout".
3. Click "Save plan".

You can also select the scale in "Statistics" and after you measure a speed. It is always the same value.

## Feedback of switches

Some switches have contacts that tell the position of the blades. Connect these contacts to free
inputs of a detector. Hradlo then knows if a switch really moved. To set the feedback:

1. In the editor, select the switch.
2. Under "Feedback", select "One sensor" or "Two sensors".
3. Enter the numbers of the sensors. No section can have the same number.
4. For one sensor, select the position in which the contact is on.
5. Save the plan.

One sensor is on in one position and off in the other. Two sensors also find a switch that stopped
between the two positions. If two switches have the same address, use two sensors. One sensor does
not notice that only one of these switches moved.

With feedback, Hradlo does this:

- The plan shows the real position, also after a start and when you move the switch by hand.
- The signal clears only after the contacts confirm all switches of the route.
- If there is no confirmation in 3 s, Hradlo sends the command again. It does this one time, and
  only if no train is on the switch.
- If the switch then still does not move, it becomes orange and the signal stays at stop.
- If a switch in a set route loses its position for 1 s, the signal goes to stop.

You can try this in the simulator. In the example, switches 5, 13 and 14 have feedback. On the tab
"Switches", click "Fault". The switch then stays where it is. To repair it, click "Fault" again.

## Switches, sensors, signals and lights

The tabs next to the list of locomotives show all switches, sensors, signals and lights. Each row
shows the state and the buttons. To open a switch, a sensor or a signal in the editor, click "Edit"
or double-click the row. For a sensor, the row also shows the number of changes and short contact
losses since the start.

For a switch, an icon shows the position as on the plan. A gap marks the leg to which the switch is not
set. The icon is green when a route locks the switch, and orange when the switch has not moved.

If a sensor loses contact, set a delay for its section in the editor. The setting is "Believe free
after". Its maximum is 60 s. The section then stays occupied until the sensor reports free for this
time. A delay of up to 4 s does not slow the trains, because a route always waits for 4 s before its
release.

The tab "Sensors" also counts the contact losses that the delay hides. There is no delay for
"occupied", because trains would then stop too late.

## Lights

The tab "Lights" shows the lights of the layout, for example street lamps. To add a light, click
"+". Enter a name and the address of an output on an accessory module. Lights and switches use the
same range of addresses. Hradlo shows the last known state until the command station reports a
different state. After the start, Hradlo sends no command to the light.

If you tick "By model time", enter a time to turn the light on and a time to turn it off. For
example, enter 18:00 and 6:00. After the start, Hradlo then sets the light for the current [model
time](automatic-operation.md#departures-by-the-clock). If you turn the light on or off by hand, it
stays in this state until its next time.

![The tab Lights](../images/en/lights.webp)

### Changeovers

A changeover has two states, for example the power supply of a track from one of two sides. To add
one:

1. Click "+" on the tab "Lights".
2. Select "Changeover with two states".
3. Enter the address and a name for each state.
4. Add the tracks in "Do not switch over when these tracks are occupied".

If one of these tracks is occupied, or a route is set over it, Hradlo does not switch over. You cannot confirm this command as for a
switch.

## Platforms, bridges and level crossings

Platforms, bridges and footbridges are only a drawing. They have no effect on trains. To add one:

1. In the editor, click "+ Platform". Then click its place on the plan.
2. Drag the ends of the line to the correct places.
3. To turn the line, press the key `R`.

To add a level crossing, click "+ Crossing" and then the track. Drag the ends of the road to the
correct places. This is also only a drawing. Hradlo does not control the barriers and does not show
if they are closed. The look "Relay desk (ČSD)" does not show level crossings on the panel.

## Direction of a ride on the line

An arrow beside a line shows the direction of the train route that is set there. It shows the full
line between the nearest switches. Thus you also see a train that comes from the other station.
Without a train route, the arrow points to both sides. If the line has a
[consent](train-routes.md#consent-of-a-line), a gray arrow shows the open direction. To add one:

1. In the editor, click "+ Arrow". Then click the line near the entry signal.
2. To move the arrow to the other side of the track, press the key `R`.

The look "Relay desk (ČSD)" does not show the arrows on the panel.

## Turntables and traversers

To add a turntable:

1. In the editor, click "+ Turntable". Then click the center of the turntable on the plan.
2. Draw the tracks up to the edge of the turntable. They appear in its properties.
3. For each track, enter the command that moves the bridge to it. The decoder of the turntable gives
   you the address and the position.
4. If necessary, enter a command for the other end of the bridge. Alternatively, enter one command
   for a half turn of the turntable.
5. Enter the "Longest time". For this time after a command, Hradlo assumes that the bridge moves.

If you tick "Traverser", the bridge moves sideways and does not turn.

![A turntable in the editor of the plan with three tracks](../images/en/turntable.webp)

To move the bridge to a track, click this track on the panel. To move the other end of the bridge
there, click the track again. The mark on the bridge identifies its ends. The tab "Switches" has the
same functions. After the start and after a lost connection, Hradlo does not know the position of
the bridge until the first command. A turntable of DCC-EX is different.

DCC-EX can control a turntable by itself, for example EX-Turntable. Hradlo then shows the position
and the movement that DCC-EX reports. To set this up:

1. On the start screen, select DCC-EX as the command station.
2. In the properties of the turntable, enter "Number of the turntable in DCC-EX".
3. For each track, enter its position in DCC-EX, from 1 to 48.
4. If necessary, enter a different position for the other end of the bridge.

If DCC-EX does not report the end of the movement within the "Longest time", Hradlo tells you. The
position of the bridge is then unknown. DCC-EX can also use a turntable with an ordinary accessory
decoder. This decoder does not report the movement, thus Hradlo waits for the "Longest time".

If a train stands across the edge of the bridge, a movement of the bridge can derail it. Thus Hradlo
asks you first in these cases:

- The bridge and the track at the bridge are occupied.
- The track at the bridge is occupied, and the bridge has no sensor.
- Hradlo does not know the position of the bridge, and no sensor reports that the bridge is free.

Train routes and automatic trains end on the last track before the turntable. Drive onto the bridge
by hand.

## Arrangement of the panel

These functions are under the three dots ("More") in the header:

- the editor of the plan
- the departure board
- the look of the plan
- the language
- the start screen

The buttons to add a locomotive and to program a decoder are above the list of locomotives.

To change the size of a part below the plan, drag the gap above it or next to it. In the same way,
you can change the width of the forms next to the plan. To get the usual size again, double-click
the gap. Hradlo remembers the sizes.

In a small window or on a small screen, all tabs are in one row. Hradlo then shows only the selected
part below the plan. The arrow at the end of the row hides this part, and the plan becomes larger. To
show it again, click the arrow or a tab. A larger touch screen also has this arrow.

The line at the bottom shows the last notice. To see all notices next to the throttles, click this
line. While a train has a fault, its name stays in this line.

The header shows the name and the address of the command station. In the editor of the plan, you can
enter a different name.

## Zoom and panels

To zoom the plan, use one of these:

- the mouse wheel
- two fingers
- the buttons in the corner of the plan
- the keys `+` and `-`

To see the full plan, press `0`. To move a zoomed plan, drag it.

A large layout can have panels. These are tabs above the plan that show parts of the layout, for
example one station. To add a panel:

1. Zoom the plan to the part.
2. Click "+ Panel".
3. Enter a name.

With "Edit panel", you can change the name, save the visible part or delete the panel. The key `0`
shows the full panel again. Panels change only the view. A train route can go from one panel to a
different panel. Each open page can show a different panel, for example on a phone.

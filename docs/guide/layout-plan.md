# Layout plan

You edit tracks, switches, signals, labels and locomotives in the application. To open the editor of
the plan, click "More" and then "Edit plan".

![Editor of the plan with a selected switch and its properties](../images/en/editor.webp)

If one switch moves to the wrong side, select it in the editor. Then tick "Wired the other way
round". For a signal, the editor shows a table of commands. Hradlo sends these commands without
changes.

## Tracks and switches in the editor

To draw a track:

1. Click "+ Track".
2. Click the plan point by point.
3. To complete the track, double-click its last point.

To add a switch, click "+ Switch" and then click the plan. Draw the tracks at least to the ends of
the switch symbol. You can also put two switches directly next to each other. If their legs meet,
Hradlo connects them.

To turn the selected switch, signal or track, press `R`. A signal then applies to the opposite
direction. A track turns by 90 degrees.

You can draw the plan first and enter the numbers of the sensors later. In the editor, Hradlo
highlights each track that has no sensor number. When you select nothing, the form shows how many
such tracks there are.

## Switches, sensors, signals and lights

The tabs next to the list of locomotives show all switches, sensors, signals and lights. Each row
shows the state and the buttons. To open a switch, a sensor or a signal in the editor, click "Edit"
or double-click the row. For a sensor, the row also shows the number of changes and short contact
losses since the start.

If a sensor loses contact, set a delay for its section in the editor. The setting is "Believe free
after". Its maximum is 60 s. The section then stays occupied until the sensor reports free for this
time. A delay of up to 4 s does not slow the trains, because a route always waits for 4 s before its
release.

The tab "Sensors" also counts the contact losses that the delay hides. There is no delay for
"occupied", because trains would then stop too late.

## Lights

The tab "Lights" shows the lights of the layout, for example street lamps. To add a light, click
"Add". Enter a name and the address of an output on an accessory module. Lights and switches use the
same range of addresses. Hradlo shows the last known state until the command station reports a
different state. After the start, Hradlo sends no command to the light.

If you tick "By model time", enter a time to turn the light on and a time to turn it off. For
example, enter 18:00 and 6:00. After the start, Hradlo then sets the light for the current [model
time](automatic-operation.md#departures-by-the-clock). If you turn the light on or off by hand, it
stays in this state until its next time.

![The tab Lights](../images/en/lights.webp)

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
the bridge until the first command.

If a train stands across the edge of the bridge, a movement of the bridge can derail it. Thus Hradlo
asks you first in these cases:

- The bridge and the track at the bridge are occupied.
- The track at the bridge is occupied, and the bridge has no sensor.
- Hradlo does not know the position of the bridge, and no sensor reports that the bridge is free.

Train routes and automatic trains end on the last track before the turntable. Drive onto the bridge
by hand.

## Arrangement of the panel

These functions are under "More" in the header:

- the editor of the plan
- the departure board
- the look of the plan
- the language
- the start screen

The buttons to add a locomotive and to program a decoder are above the list of locomotives.

To change the size of a part below the plan, drag the gap above it or next to it. In the same way,
you can change the width of the forms next to the plan. To get the usual size again, double-click
the gap. Hradlo remembers the sizes.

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

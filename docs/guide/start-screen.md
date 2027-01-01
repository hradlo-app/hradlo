# Start screen

Select a profile. Then select one of the two modes:

- **Simulator** moves simulated trains on the plan of the profile. It does not need a command
  station.
- **Control the layout** connects to the command station. Let only one program control the layout.
  Close all other programs first. After the connection, nothing moves until you give a command.

![The start screen with the profile, the simulator and the real layout](../images/en/start.webp)

If a different Hradlo already controls the layout on the same LocoNet, the second Hradlo does not
open the panel. It shows the message "Another Hradlo controls the layout" and sends no commands. To
control the layout from the second computer:

1. On the first computer, click "Other devices". Hradlo shows the address and the code. If the
   button is not there, turn on "Allow control from other devices" as shown below.
2. On the second computer, enter the address and click "Open the panel". The panel of the first
   computer opens in the browser.
3. Enter the code.

If the first Hradlo is closed, click "Try again". The second Hradlo then controls the layout.

The second Hradlo cannot find these programs and systems:

- programs that are not Hradlo
- Hradlo up to version 0.2.8
- command stations without LocoNet

To control the layout from more than one computer, start Hradlo on only one of them. On the other
computers, open its panel in a browser. See "Allow control from other devices" below.

The command station of the profile is above "Control the layout". To see its type and address, click
"Change…". Hradlo also shows them in these cases:

- The address is missing.
- Hradlo cannot find the USB port.
- The connection fails.

![Selection of the command station and its address](../images/en/station.webp)

"Settings…" contains:

- **Allow control from other devices**: Other devices in your network can open the panel at the
  address that you see there. The setting applies from the next start of the simulator or of the
  control. It stays on until you turn it off.
- **Look for a new version after the start**: See [Installation and updates](installation.md).

![Settings with the address and the code for other devices](../images/en/devices.webp)

To connect a device:

1. Open the address in the browser of the device.
2. Enter the code with six digits. Hradlo shows it in the settings and on the panel under "Other
   devices".

You can also point the camera of the device at the QR code. The QR code contains the address and the
code.

Hradlo shows the code only on its own computer. Each device needs the code only one time. After each
start of Hradlo, the code is different, but the devices stay signed in. After five wrong codes,
Hradlo accepts no code for one minute. To make each device enter a new code, click "Sign out all
devices" under "Other devices".

The connection has no encryption. Use it only in a network that you trust. Do not open it to the
internet.

To go back to the start screen, press Esc on the panel. You can also click the three dots ("More")
and then "Start screen". Hradlo asks you first. Then it stops all trains and cancels all train
routes. The same happens when you close Hradlo.

Esc has a different effect in these cases:

- While you select the destination of a route, Esc cancels the selection.
- While you draw a track in the editor of the plan, Esc cancels this track.
- While a timetable is open, Esc closes it.

After the start, Hradlo shows its logo for three seconds. To skip it, press a key or click. If your
system reduces motion, Hradlo does not show the logo.

## Language

Hradlo selects its language from the languages of your system:

- Czech, if Czech is one of them
- German, if German is before English
- English in all other cases

You can change the language on the start screen and on the panel under the three dots ("More"). The
change applies to all open pages. Hradlo remembers it. Hradlo does not translate the names on your
plan. In German, settings that only one model of decoder has keep their English names.

## Look of the plan

The plan can look like the control panel of a real railway. To select the look, click the three dots
("More") on the panel. Each device has its own look.

To see what the colors and marks mean, click "Legend" on the right above the plan. The legend opens
beside the plan and uses the selected look. It shows only the marks that your plan can have. To close
the legend, click "Legend" again.

| Look | Free track | Train route | Shunting route | Occupied | Flickering sensor, faulty route |
|---|---|---|---|---|---|
| JOP (Czechia) | gray | green | white | red | orange |
| Relay desk (ČSD) | not lit | white | white | red | orange |
| ESTW (Germany) | yellow | green | blue | red | pink |
| IECC (Great Britain) | gray | white | white | red | orange |

![The look JOP](../images/en/jop.webp)
![The look Relay desk](../images/en/desk.webp)
![The look ESTW](../images/en/estw.webp)
![The look IECC](../images/en/iecc.webp)

If a signal permits a ride, it is green. If it shows stop, it is gray in the JOP and white on the relay
desk. In the other two looks, it is red. In the JOP, a signal is white when it permits shunting, and it
flashes white when it shows the call-on aspect.

In the ESTW, a signal is white when it permits shunting. With the call-on aspect, it is red with a white
edge. A track without a sensor is white. The numbers of trains are yellow.

In the IECC, a signal is yellow when it shows caution. The post of a signal is white when a route starts
there, also before the signal clears. If the signal permits shunting or shows the call-on aspect, it is
red with a white edge.

The colors of tracks, routes and signals in the JOP follow the Czech requirements ZTP 5/2000, edition IV.
Some things are different. For example, the numbers of trains on a line are in the track, and a fault is
orange. In a set route, only the way of the train is red. The ESTW and the IECC follow the manuals of
signal box simulators. The relay desk follows photos of real desks.

On the relay desk, a signal is a button in the track. Its lamps and its name are next to the track,
on the right of the driver. A signal has these lamps:

- one white lamp for shunting
- green and white, if the signal also permits shunting (at stop, these lamps are dark)
- green, red, yellow and white for all other signals

Yellow together with green shows a restriction. The tab "Signals" shows the exact aspect.

## Sounds

One short sound tells you that a switch, a signal or a turntable moved. Two tones tell you about a
fault of a train or a lost connection. To turn the sounds off, use "Sounds" under the three dots
("More"). Each device has its own setting. A browser plays sounds only after your first click on the
page.

## Window

The window opens in the same size as before. This includes a maximized window and full screen.

## About Hradlo

The window "About Hradlo" shows the version, the system and the license. It also has links to the
website, to the source code and to the page for reports. The button is on the start screen and on
the panel under the three dots ("More").

If you report a problem, click "Copy" and paste the version and the system into your report.

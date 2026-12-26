<p align="center"><img src="tools/icon.svg" width="120" alt=""></p>

<h1 align="center">Hradlo</h1>

<p align="center">
  A complete program for model railway control, with advanced automation.<br>
  For macOS, Windows and Linux, in English, Czech and German.
</p>

<p align="center">
  <b><a href="https://github.com/hradlo-app/hradlo/releases/latest">Download</a></b> ·
  <a href="https://hradlo-app.github.io/hradlo/">Website with a video</a> ·
  User guide in <a href="https://hradlo-app.github.io/hradlo/guide/first-steps.html">English</a>,
  <a href="https://hradlo-app.github.io/hradlo/cs/guide/first-steps.html">Czech</a> and
  <a href="https://hradlo-app.github.io/hradlo/de/guide/first-steps.html">German</a> ·
  <a href="https://hradlo-app.github.io/hradlo/command-stations.html">Command stations</a>
</p>

<img src="docs/images/panel.png" alt="Control panel with two stations and three trains running by themselves">

## What it can do

- **Automatic operation.** Trains run by timetables, set their own routes, select a free track in
  the station and wait for each other. They can leave by the clock. A departure board can be on a
  different screen.
- **Sending a train.** Click the destination of the train. You can add stops on the way. The train
  goes there automatically.
- **Control panel.** The plan of your layout looks like a Czech railway control panel. Occupied
  tracks are red and set routes are green. The plan shows the names of the trains.
- **Train routes.** Click a signal and a track. Hradlo moves the switches, locks the route and
  clears the signal.
- **Rules.** A rule tells the layout what to do automatically. For example, the lights turn on when
  a train enters a section.
- **Several locomotives in one train.** You can also move turntables and traversers from the plan.
- **Programming of decoders.** You change named settings, not CV numbers. The catalogue has
  approximately 3,900 models.
- **Simulator.** Try all functions on your own plan, without the real layout.

## Download

| System | File |
|---|---|
| Windows 10 and 11 | [Hradlo-Setup.exe](https://github.com/hradlo-app/hradlo/releases/latest/download/Hradlo-Setup.exe) |
| macOS 11 and newer | [Hradlo.dmg](https://github.com/hradlo-app/hradlo/releases/latest/download/Hradlo.dmg) |
| Ubuntu 22.04, Debian 12 and newer | [hradlo-linux-amd64.deb](https://github.com/hradlo-app/hradlo/releases/latest/download/hradlo-linux-amd64.deb) |
| Other Linux | [hradlo-linux-x86_64.tar.gz](https://github.com/hradlo-app/hradlo/releases/latest/download/hradlo-linux-x86_64.tar.gz) |

Windows and macOS show a warning at the first start, because the packages do not have a paid
certificate. See [Installation and
updates](https://hradlo-app.github.io/hradlo/guide/installation.html).

## First steps

1. **Look at the example.** Start the **Simulator**. A small example with two stations opens. In the
   list of locomotives, click "Start timetable" for one train. The guide on the right shows you all
   functions.
2. **Draw your layout.** On the start screen, click "New…". Make a profile with an empty plan. In
   the simulator, click "Edit plan" and draw the layout.
3. **Connect.** Close all other programs that control the layout. Select your command station. Click
   **Control the layout**. Make sure that the occupied tracks on the plan agree with the layout.
4. **Drive.** Try one switch and one signal first. Then drive one locomotive. Then drive more
   trains.

## Command stations

Hradlo supports LocoNet, Roco Z21, Lenz XpressNet, DCC-EX, NCE, ESU ECoS and Märklin Central
Station.

We tested only LocoNet over the network on a real layout. We tested the others with imitations. Thus
start with one switch and one locomotive. The page [Command
stations](https://hradlo-app.github.io/hradlo/command-stations.html) describes the connection and
the numbers of sensors.

## Reporting a problem

Write to [Issues](https://github.com/hradlo-app/hradlo/issues) in English, Czech or German. Include
this information:

- what you did, what happened and what you expected
- the version of Hradlo, your system and your command station
- the file that "Save the record" above the notices makes ([contents of the
  file](https://hradlo-app.github.io/hradlo/guide/records.html#record-of-the-operation))

Issues are public. The record contains names from your plan and the address of the command station
in your network. Tell us also if your command station works with a real layout.

## More

- [User guide](https://hradlo-app.github.io/hradlo/guide/first-steps.html): the plan, routes,
  timetables and decoders
- [Development](https://hradlo-app.github.io/hradlo/development.html): how to run Hradlo from the
  source, the tests and the parts of the code

## License

Copyright 2026 Petr Matousek. Hradlo is free software. You can use it, change it and give it to
other people under the [GNU General Public License](LICENSE), version 3 or later. If you give a
changed version to other people, you must also give them its source code under the same license.
There is no warranty.

The catalogue of decoders is a separate file. Its license is the GNU General Public License,
version 2. See [its origin](data/decoders/README.md).

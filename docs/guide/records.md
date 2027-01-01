# Messages and records

## Messages to the command station

The tab "Sent commands" is next to the notices. It shows all commands from Hradlo in words and as
exact bytes. It can also show the answers of the command station.

![Commands sent to the command station, in words and as bytes](../images/en/commands.webp)

## Record of the operation

Hradlo records what happens and when. The record contains notices, requests of the user, and
messages to and from the command station. The files are in the folder `layout.logs` of the
[profile](profiles.md). Each day has its own file, for example `2026-12-24.txt`. The simulator has
its own files, for example `2026-12-24-simulator.txt`. Hradlo deletes files that are older than 14
days. When a file reaches 20 MB, Hradlo adds only notices and requests to it.

To report a fault:

1. Click "Save the record" above the notices. Hradlo writes one file to the folder
   `layout.logs/reports`.
2. Attach this file to your report.

The file contains the end of the record, the state of the layout and the plan. Thus it contains
names from your plan and the address of the command station in your network. Hradlo does not send
the file.

## Statistics

Hradlo counts what happens on the layout. To see it, click the three dots ("More") and then
"Statistics". The window has three tabs:

- **Overview**: The length of the tracks, the longest track, the stations and the distance covered
  by the trains.
- **Tracks**: How many times a train came, how long the track was occupied, and the short losses
  of contact.
- **Switches**: How many times each switch moved.

![The window Statistics](../images/en/statistics.webp)

Click the head of a column to sort the table. Many losses on one track show where to clean the
rails.

If you select the scale, the overview also shows the lengths in reality. Hradlo knows only the
lengths that you enter in the editor of the plan.

To count from zero, click "Reset" and then "Really reset?". The hours of the
locomotives stay. The simulator has its own numbers.

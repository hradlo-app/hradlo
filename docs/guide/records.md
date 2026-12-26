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

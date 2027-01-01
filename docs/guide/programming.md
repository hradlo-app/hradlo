# Programming decoders

To open the settings of a decoder:

1. Click "…" in the row of the locomotive and then "Edit the locomotive".
2. Click "Programming…". If you changed something, Hradlo saves it first.

The page "Overview" contains the settings that all decoders have:

- start, acceleration, braking and top speed
- direction
- address
- any single CV

Hradlo writes changes to the decoder only after you confirm them.

![Settings of a decoder read from a locomotive](../images/en/decoder.webp)

If Hradlo knows the type of the decoder, it shows more pages, for example motor, speed table,
functions, lights and sound. The catalogue has approximately 3,900 models in 829 families. To find
the type on the programming track, click "Recognize". To select the type by its name, click
"Choose". For some decoders, you can also restore the factory values.

- **On the programming track**: Put only the selected locomotive there. Hradlo first checks its
  address, so that it does not write to a wrong locomotive. Hradlo reads each value before the
  change and again after the change.
- **On the main track**: Hradlo can write values, but it cannot read them. You cannot change the
  address there.
- Before you program a decoder, stop all trains and pause automatic operation.
- Hradlo keeps the old values, so that you can undo a change. You can compare a backup with the
  decoder and restore it.
- You can import values from a different program. Hradlo reads the `.xml` files in the `roster`
  folder of that program. It finds each locomotive by its address and imports the type of its
  decoder.

Values and backups are next to the plan in `layout.decoders.json`. You can read values only if the
command station returns them.

## Accessory modules

The tab "Modules" next to the list of locomotives shows the modules for switches and signals. To add
a module:

1. Disconnect the locomotives and the track from the output for the programming track.
2. Connect only the module to this output. Connect the power supply of the module.
3. Click the tab "Modules" and then "+".
4. Enter the name and the address of the module, or import its files.

If you do not know the address, click "What is on the programming track?". To change the settings of a
module, click "Edit" in its row.

Hradlo never writes to modules on the main track. Hradlo does not support modules that need LocoNet
for their programming.

## The catalogue

The catalogue does not contain CVs that need the special access of TCS WOW decoders. If a text of
the catalogue has no translation, it stays in English.

The catalogue is the file `data/decoders/definitions.bin`. Its license is the GNU General Public
License, version 2. The file
[data/decoders/README.md](https://github.com/hradlo-app/hradlo/blob/main/data/decoders/README.md)
describes its origin and its update. Without the catalogue, Hradlo shows only the page that is
common to all decoders.

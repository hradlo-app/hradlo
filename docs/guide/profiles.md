# Profiles

Hradlo contains no layout of its own. Each layout is a profile in its own folder on your computer.
You select the profile on the start screen.

The profile "Example" is always there. It is a small layout with three stations and four trains. When
a new version of Hradlo brings a new example, Hradlo updates this profile. If you changed the example,
Hradlo keeps your profile as "Example (previous)" and adds the new example. To get the original
example back, click "More" and then "Restore…".

To make a new profile, click "New…". Each profile has its own name. A new profile starts from one of
these:

- the example
- an empty plan
- a copy of the selected profile, where you can safely try changes
- a file, for example from a different computer

Other actions for the selected profile are under "More".

![A new profile begins with an example, an empty plan, a copy or a file](../images/en/profile.webp)

| System | Folder with the profiles |
|---|---|
| macOS | `~/Library/Application Support/Hradlo/profiles` |
| Windows | `%APPDATA%\Hradlo\profiles` |
| Linux | `~/.config/Hradlo/profiles` |

To open the folder of a profile, click "More" and then "Show files". The folder contains:

- the plan `layout.json` and its previous version `layout.backup.json`
- the values of decoders
- the pictures and the hours of locomotives
- the positions of trains
- the [record of the operation](records.md#record-of-the-operation)

"Delete…" does not erase the profile. It moves the profile to the folder `deleted` next to the
folder `profiles`. Old versions of Hradlo had only one layout. Hradlo makes a profile from it
automatically.

To copy a profile to a different computer:

1. Click "More" and then "Save to one file". Hradlo writes a `.hradlo` file to your folder for
   downloads.
2. Copy this file to the other computer.
3. On the other computer, click "New…" and select the file.

The file contains the plan, the values of decoders with their backups, the pictures and the data
about locomotives. It does not contain the positions of trains and the records. You can also keep
the file as a backup.

**The simulator uses the layout of the selected profile.** You can try each change of the plan there
immediately after you save it. The simulator calculates the lengths of tracks from the drawing and
from the times in the timetables. Thus trains stop at approximately the correct position. Adjust the
times for the real layout on the real layout.

You can also enter the real length of a section in the editor of the plan ("Length in cm"). The
simulator then uses this length.

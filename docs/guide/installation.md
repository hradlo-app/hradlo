# Installation and updates

Download the package for your system from the [last
release](https://github.com/hradlo-app/hradlo/releases/latest).

| System | Package | First start |
|---|---|---|
| Windows 10 and 11 (64-bit) | `Hradlo-Setup.exe` | Start the installer. It does not need an administrator. If "Windows protected your PC" appears, click "More info" and then "Run anyway". |
| macOS 11 and newer | `Hradlo.dmg` | Open the file. Drag Hradlo to Applications. macOS blocks the first start. Open System Settings, Privacy & Security. Click "Open Anyway". |
| Ubuntu 22.04, Debian 12 and newer (x86-64) | `hradlo-linux-amd64.deb` | Run `sudo apt install ./hradlo-linux-amd64.deb`. Then start Hradlo from the menu. |
| Ubuntu 22.04, Debian 12 and newer (ARM, 64-bit, also Raspberry Pi) | `hradlo-linux-arm64.deb` | Run `sudo apt install ./hradlo-linux-arm64.deb`. Then start Hradlo from the menu. |
| Other Linux (x86-64) | `hradlo-linux-x86_64.tar.gz` | Install GTK 3 and WebKitGTK 4.1. Extract the file. Run `./hradlo/hradlo`. |
| Other Linux (ARM, 64-bit) | `hradlo-linux-aarch64.tar.gz` | Install GTK 3 and WebKitGTK 4.1. Extract the file. Run `./hradlo/hradlo`. |

The warnings appear because the packages do not have a paid certificate. Keep the folder `decoders`
next to the program. It contains the catalogue of decoders.

On Windows, Hradlo needs WebView2 from Microsoft for its window. If it is missing, the installer adds it
from the internet. If the window closes immediately after the start or stays empty, install
[WebView2](https://developer.microsoft.com/microsoft-edge/webview2/) yourself.

## Updates

After the start, Hradlo asks GitHub for the last release. If there is a newer version, the start
screen shows what is new and "Install and restart". It also shows the changes of the versions that
you skipped. When you click "Install and restart", Hradlo does these steps:

1. It downloads the package.
2. It compares the package with the checksum from GitHub.
3. It replaces the application and starts again.

Your profiles do not change. Hradlo installs nothing without your click. It installs nothing while
the panel is open, so no train can move during an update. Without an internet connection, nothing
happens.

![The start screen offers a new version](../images/en/update.webp)

Hradlo cannot replace itself in these cases:

- You installed it from the `.deb` package.
- You built it from the source code.
- It is in a folder where you cannot write, for example `C:\Program Files`.
- GitHub gave only the number of the new version.

The start screen then opens only the page of the release. On Windows, the installation and the
updates do not need an administrator.

The question to GitHub contains no data about you or your layout. To turn it off, click "Settings…"
on the start screen. Then clear "Look for a new version after the start".

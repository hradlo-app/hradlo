#!/bin/sh
# Builds the disk image for macOS: "target/Hradlo.dmg" with the application for both kinds
# of processors. UNIVERSAL=0 makes it only for the one of this Mac.
set -e
cd "$(dirname "$0")/.."
UNIVERSAL="${UNIVERSAL:-1}" ./tools/build_app.sh
DISK=target/disk
rm -rf "$DISK" target/Hradlo.dmg
mkdir -p "$DISK"
# an ordinary copy would lose the signature
ditto target/Hradlo.app "$DISK/Hradlo.app"
ln -s /Applications "$DISK/Applications"
# the system sometimes still looks through the new files
for wait in 2 5 10 0; do
  hdiutil create -quiet -ov -volname Hradlo -fs HFS+ -format UDZO -srcfolder "$DISK" target/Hradlo.dmg && break
  [ $wait = 0 ] && exit 1
  sleep $wait
done
rm -rf "$DISK"
echo "Done: target/Hradlo.dmg"

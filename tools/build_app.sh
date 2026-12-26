#!/bin/sh
# Builds the macOS application: "target/Hradlo.app"
# UNIVERSAL=1 makes it run on Macs with an Intel processor too
set -e
cd "$(dirname "$0")/.."
VERSION=$(cargo pkgid | sed 's/.*[#@]//')
if [ "$UNIVERSAL" = 1 ]; then
  cargo build --release --target aarch64-apple-darwin --target x86_64-apple-darwin
  mkdir -p target/release
  lipo -create -output target/release/hradlo target/aarch64-apple-darwin/release/hradlo target/x86_64-apple-darwin/release/hradlo
else
  cargo build --release
fi
APP="target/Hradlo.app"
mkdir -p "$APP/Contents/MacOS" "$APP/Contents/Resources"
cp target/release/hradlo "$APP/Contents/MacOS/hradlo"
# definitions of decoders from JMRI, separate data with their own licence
mkdir -p "$APP/Contents/Resources/decoders"
cp data/decoders/* "$APP/Contents/Resources/decoders/"
cp LICENSE "$APP/Contents/Resources/"
ICONS=target/icon.iconset
mkdir -p "$ICONS"
for n in 16 32 128 256 512; do
  sips -s format png -z $n $n tools/icon.svg --out "$ICONS/icon_${n}x$n.png" >/dev/null
  sips -s format png -z $((n * 2)) $((n * 2)) tools/icon.svg --out "$ICONS/icon_${n}x$n@2x.png" >/dev/null
done
iconutil -c icns "$ICONS" -o "$APP/Contents/Resources/icon.icns"
cat > "$APP/Contents/Info.plist" <<P
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
<key>CFBundleName</key><string>Hradlo</string>
<key>CFBundleDisplayName</key><string>Hradlo</string>
<key>CFBundleIdentifier</key><string>local.hradlo</string>
<key>CFBundleExecutable</key><string>hradlo</string>
<key>CFBundleIconFile</key><string>icon</string>
<key>CFBundlePackageType</key><string>APPL</string>
<key>CFBundleShortVersionString</key><string>$VERSION</string>
<key>CFBundleVersion</key><string>1</string>
<key>NSHighResolutionCapable</key><true/>
<key>NSLocalNetworkUsageDescription</key><string>Připojení k centrále kolejiště v domácí síti.</string>
<key>NSAppTransportSecurity</key><dict><key>NSAllowsLocalNetworking</key><true/></dict>
</dict></plist>
P
codesign --force --sign - "$APP"
echo "Done: $APP"

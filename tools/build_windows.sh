#!/bin/sh
# Builds the installer for Windows: "target/Hradlo-Setup.exe". Runs in Git Bash and needs
# Inno Setup 6 (https://jrsoftware.org/isinfo.php).
set -e
cd "$(dirname "$0")/.."
VERSION=$(cargo pkgid | sed 's/.*[#@]//')
# nothing from Visual C++ has to be installed then
RUSTFLAGS="-C target-feature=+crt-static" cargo build --release --target x86_64-pc-windows-msvc
FOLDER=target/windows/Hradlo
rm -rf target/windows target/Hradlo-Setup.exe
mkdir -p "$FOLDER/decoders"
cp target/x86_64-pc-windows-msvc/release/hradlo.exe "$FOLDER/Hradlo.exe"
cp LICENSE "$FOLDER/"
# the program looks for the definitions of decoders next to itself
cp data/decoders/* "$FOLDER/decoders/"
# Git Bash would take the option for a path
MSYS2_ARG_CONV_EXCL="*" "/c/Program Files (x86)/Inno Setup 6/ISCC.exe" /Qp "/DVersion=$VERSION" "tools\\windows_setup.iss"
echo "Done: target/Hradlo-Setup.exe"

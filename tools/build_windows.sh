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
# The window needs WebView2, which older Windows may not have. This small program from Microsoft
# downloads and installs it. Its content changes, so the signature is checked, not a checksum.
WEBVIEW=target/windows/MicrosoftEdgeWebview2Setup.exe
curl --fail --silent --show-error --location --retry 3 --proto =https --proto-redir =https \
  --output "$WEBVIEW" "https://go.microsoft.com/fwlink/p/?LinkId=2124703"
# modules of a newer PowerShell would not load here
env -u PSModulePath powershell -NoProfile -Command "
  \$s = Get-AuthenticodeSignature '$WEBVIEW'
  if (\$s.Status -ne 'Valid' -or \$s.SignerCertificate.Subject -notmatch 'O=Microsoft Corporation') {
    Write-Host 'WebView2 is not signed by Microsoft:' \$s.Status; exit 1
  }"
# Git Bash would take the option for a path
MSYS2_ARG_CONV_EXCL="*" "/c/Program Files (x86)/Inno Setup 6/ISCC.exe" /Qp "/DVersion=$VERSION" "tools\\windows_setup.iss"
echo "Done: target/Hradlo-Setup.exe"

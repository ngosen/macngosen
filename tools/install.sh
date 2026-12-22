#!/bin/bash
# Installs build/NgoSenDev.app for the current user and asks macOS to register it.
#
#   tools/install.sh
#
# Before touching anything it records the input sources this account has, so
# tools/uninstall.sh can show what changed. Run tools/check.sh first.
set -euo pipefail
cd "$(dirname "$0")/.."

app=build/NgoSenDev.app
dest="$HOME/Library/Input Methods/NgoSenDev.app"
state="$HOME/Library/Application Support/macngosen-dev"
[ -d "$app" ] || { echo "install: $app is missing, run tools/build.sh" >&2; exit 2; }

mkdir -p "$state" "$HOME/Library/Input Methods"
# The first snapshot is the one to restore to: a second install must not replace it.
if [ ! -e "$state/input-sources-before.plist" ]; then
    defaults export com.apple.HIToolbox "$state/input-sources-before.plist"
    echo "saved: $state/input-sources-before.plist"
fi

pkill -f "$dest/Contents/MacOS/NgoSen" 2> /dev/null || true
rm -rf "$dest"
cp -R "$app" "$dest"
echo "installed: $dest"

"$dest/Contents/MacOS/NgoSen" --register || echo "install: macOS refused the registration (see the status above)" >&2
echo "Next: log out and in if no source is listed, then add Ngó Sen Dev in System Settings > Keyboard > Input Sources."

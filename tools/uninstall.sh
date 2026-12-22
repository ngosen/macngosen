#!/bin/bash
# Removes the development input method and reports what is left of it.
#
#   tools/uninstall.sh
#
# Exits 1 when something of the install remains, so "uninstalled" is checked, not assumed.
# Safe to run twice.
set -uo pipefail

dest="$HOME/Library/Input Methods/NgoSenDev.app"
state="$HOME/Library/Application Support/macngosen-dev"
id=io.github.ngosen.inputmethod.NgoSenDev
left=0

if [ -x "$dest/Contents/MacOS/NgoSen" ]; then
    "$dest/Contents/MacOS/NgoSen" --disable || true
fi
pkill -f "$dest/Contents/MacOS/NgoSen" 2> /dev/null || true
rm -rf "$dest"

[ ! -e "$dest" ] && echo "ok    bundle removed" || { echo "LEFT  $dest"; left=1; }
if pgrep -f "$dest/Contents/MacOS/NgoSen" > /dev/null; then echo "LEFT  process still running"; left=1; else echo "ok    no process"; fi
if defaults read com.apple.HIToolbox 2> /dev/null | grep -q "$id"; then
    echo "LEFT  $id is still listed in the input source preferences"
    echo "      remove it in System Settings > Keyboard > Input Sources, then run this again"
    left=1
else
    echo "ok    not in the input source preferences"
fi
if [ -e "$state/input-sources-before.plist" ]; then
    echo "note  the list from before the first install is in $state/input-sources-before.plist"
fi
exit "$left"

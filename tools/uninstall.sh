#!/bin/bash
# Removes the development input method and reports what is left of it.
#
#   tools/uninstall.sh
#   sudo RELEASE=1 tools/uninstall.sh    the release an installer put into /Library
#
# Exits 1 when something of the install remains, so "uninstalled" is checked, not assumed.
# Safe to run twice.
set -uo pipefail

dest="$HOME/Library/Input Methods/NgoSenDev.app"
state="$HOME/Library/Application Support/macngosen-dev"
id=io.github.ngosen.inputmethod.NgoSenDev
left=0
# Under sudo the home folder and the preferences asked below are root's: the user's are meant.
user=${SUDO_USER:-$(id -un)}
as_user() { if [ "$(id -un)" = "$user" ]; then "$@"; else sudo -u "$user" "$@"; fi; }
if [ "${RELEASE:-}" = 1 ]; then
    dest="/Library/Input Methods/NgoSen.app"
    id=io.github.ngosen.inputmethod.NgoSen
    state=
    if [ -e "$dest" ] && [ "$(id -u)" != 0 ]; then
        echo "uninstall: $dest belongs to the system, run this with sudo" >&2
        exit 2
    fi
fi

if [ -x "$dest/Contents/MacOS/NgoSen" ]; then
    as_user "$dest/Contents/MacOS/NgoSen" --disable || true
fi
pkill -f "$dest/Contents/MacOS/NgoSen" 2> /dev/null || true
rm -rf "$dest"

[ ! -e "$dest" ] && echo "ok    bundle removed" || { echo "LEFT  $dest"; left=1; }
if pgrep -f "$dest/Contents/MacOS/NgoSen" > /dev/null; then echo "LEFT  process still running"; left=1; else echo "ok    no process"; fi
# The installer's record of what it put there, so that a later install is a fresh one.
if [ "${RELEASE:-}" = 1 ] && pkgutil --pkg-info "$id.pkg" > /dev/null 2>&1; then
    pkgutil --forget "$id.pkg" > /dev/null 2>&1 && echo "ok    installer record removed" || { echo "LEFT  the installer's record of $id.pkg"; left=1; }
fi
# What the user typed and stored stays: settings and learned words are theirs to delete.
# The whole identifier: the release's is the beginning of the development build's.
listed() { as_user defaults read com.apple.HIToolbox 2> /dev/null | grep -qE "(^|[^A-Za-z0-9._-])$1([^A-Za-z0-9._-]|\$)"; }
if listed "$id"; then
    echo "LEFT  $id is still listed in the input source preferences"
    echo "      remove it in System Settings > Keyboard > Input Sources, then run this again"
    left=1
else
    echo "ok    not in the input source preferences"
fi
if [ -n "$state" ] && [ -e "$state/input-sources-before.plist" ]; then
    echo "note  the list from before the first install is in $state/input-sources-before.plist"
fi
exit "$left"

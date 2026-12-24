#!/bin/bash
# Proves that the measuring tool sees each deliberate defect: installs a
# FAULTS=1 build over the development bundle, runs the tool once per defect,
# and puts the ordinary build back. Run from the repository root, with a
# measure binary built. Changes the installed input method while it runs.
#
#   [ONLY=omnibox] tools/measure/controls/faults.sh [measure options, e.g. --allow-other-tools]
set -uo pipefail
cd "$(dirname "$0")/../../.."

installed="$HOME/Library/Input Methods/NgoSenDev.app"
domain=io.github.ngosen.inputmethod.NgoSenDev
measure=tools/measure/.build/release/measure
work=$(mktemp -d)

put() { # bundle: replace the installed one and restart its process
    rm -rf "$installed" && cp -R "$1" "$installed"
    pkill -f 'NgoSenDev.app/Contents/MacOS/NgoSen' || true
    sleep 1
    open -g "$installed"
    sleep 3
}
restore() {
    defaults delete "$domain" Fault 2> /dev/null || true
    put "$work/ordinary.app"
    if grep -q 'fault executed' "$installed/Contents/MacOS/NgoSen"; then
        echo "DANGER: the installed input method still contains deliberate defects"
        exit 9
    fi
    echo "restored: the installed input method has no deliberate defect"
    rm -rf "$work"
}
trap restore EXIT

tools/build.sh > /dev/null && cp -R build/NgoSenDev.app "$work/ordinary.app" || exit 2
FAULTS=1 tools/build.sh > /dev/null && cp -R build/NgoSenDev.app "$work/faulty.app" || exit 2
# Leave the ordinary build in build/, where install.sh takes it from.
tools/build.sh > /dev/null || exit 2
put "$work/faulty.app"

control() { # defect, then the measure arguments
    local defect=$1 start
    shift
    # ONLY=<word> runs the controls whose line holds that word.
    if [ -n "${ONLY:-}" ] && [[ "$defect $*" != *"$ONLY"* ]]; then return; fi
    defaults write "$domain" Fault "$defect"
    start=$(date '+%Y-%m-%d %H:%M:%S')
    echo "=== $defect: measure $*"
    "$measure" "$@"
    echo "exit $?; defect ran $(/usr/bin/log show --start "$start" --style compact \
        --predicate 'subsystem == "io.github.ngosen.inputmethod"' 2> /dev/null | grep -c "fault executed: $defect") times"
}

control double-key field marks "$@"
control swallow-key field marks "$@"
control no-memory field marks "$@"
control ban-lifts field marks "$@"
control no-password field marks "$@"
control warp-erase terminal dev.warp.Warp-Stable marks "$@"
control ignore-plain document com.apple.TextEdit plain "$@"
# The address bar's cases are judged too: a doubled key must turn them red.
control double-key omnibox com.google.Chrome marks "$@"
# A word is edited while a suggestion is selected next to it.
control ignore-selection omnibox com.google.Chrome marks "$@"

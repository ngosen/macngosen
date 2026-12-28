#!/bin/bash
# The one check to run before merging: builds the app and verifies the bundle.
#
#   tools/check.sh
#   RELEASE=1 VERSION=1.0.0 tools/check.sh    the same checks on build/NgoSen.app
#
# Each bundle check guards a way macOS is reported to refuse an input method
# without saying why.
set -euo pipefail
cd "$(dirname "$0")/.."

cargo test -p macngosen-field -p macngosen-settings
mkdir -p build
swiftc -O -o build/keyline tools/keyline/main.swift app/Sources/NgoSen/KeyLine.swift
build/keyline
rm build/keyline
swiftc -O -o build/state tools/state/main.swift app/Sources/NgoSen/StateText.swift
build/state
rm build/state
tools/build.sh
app=build/$([ "${RELEASE:-}" = 1 ] && echo NgoSen || echo NgoSenDev).app
plist=$app/Contents/Info.plist
fails=0
total=0
check() { # name, command...
    local name=$1
    shift
    total=$((total + 1))
    if "$@" > /dev/null 2>&1; then echo "ok    $name"; else echo "FAIL  $name"; fails=$((fails + 1)); fi
}
value() { /usr/libexec/PlistBuddy -c "Print :$1" "$plist"; }

id=$(value CFBundleIdentifier)
class=$(value InputMethodServerControllerClass)

check "Info.plist parses" plutil -lint "$plist"
check "bundle id has an inputmethod segment" grep -q '\.inputmethod\.' <<< "$id"
check "connection name is <bundle id>_Connection" test "$(value InputMethodConnectionName)" = "${id}_Connection"
check "input source id is the bundle id" test "$(value TISInputSourceID)" = "$id"
# The name in the class data is what the Objective-C runtime looks up; the
# symbol next to the class list entry is not always printed.
# Not grep -q: it stops at the first match, and otool cut off in mid-output fails the pipe.
has_class() { otool -ov "$app/Contents/MacOS/NgoSen" | grep -E "^ +name +0x[0-9a-f]+ $1\$" >/dev/null; }
check "controller class is in the binary's class list" has_class "$class"
check "executable named in Info.plist exists" test -x "$app/Contents/MacOS/$(value CFBundleExecutable)"
check "menu icon named in Info.plist exists" test -f "$app/Contents/Resources/$(value tsInputMethodIconFileKey)"
# A second definition of a name the core also exports would be picked silently.
check "binary defines each mnf_ function once" test "$(nm "$app/Contents/MacOS/NgoSen" | grep -c ' T _mnf_key$')" = 1
no_faults() { ! grep -q 'fault executed' "$app/Contents/MacOS/NgoSen"; }
check "no deliberate defect is compiled in" no_faults
helper="$app/Contents/Helpers/NgoSenSettings.app"
helper_value() { /usr/libexec/PlistBuddy -c "Print :$1" "$helper/Contents/Info.plist" 2>/dev/null; }
# Under the input method's own identifier the open window keeps macOS from starting the input method.
check "settings window has an identifier of its own" test "$(helper_value CFBundleIdentifier)" = "$id.settings"
check "settings window is no input method" test -z "$(helper_value InputMethodConnectionName)$(helper_value TISInputSourceID)"
check "settings window's executable exists" test -x "$helper/Contents/MacOS/$(helper_value CFBundleExecutable)"
check "application icon named in Info.plist exists" test -s "$app/Contents/Resources/$(value CFBundleIconFile).icns"
if [ "${RELEASE:-}" = 1 ]; then
    # Permanent once users install a release: a change here is the maintainer's to make.
    check "release has the identifier chosen for it" test "$id" = io.github.ngosen.inputmethod.NgoSen
    check "release runs on Apple silicon and Intel" test "$(lipo -archs "$app/Contents/MacOS/NgoSen" | tr ' ' '\n' | sort | xargs)" = "arm64 x86_64"
    # A development certificate is named after an Apple ID, readable in every copy downloaded.
    no_personal_name() { ! codesign -dvv "$app" 2>&1 | grep -q '^Authority=Apple Development'; }
    check "release is not signed with a development certificate" no_personal_name
    # The bytes themselves: `strings` does not print what sits in the symbol table.
    no_home() { ! LC_ALL=C grep -aq "$HOME" "$app/Contents/MacOS/NgoSen"; }
    check "release does not name the builder's home folder" no_home
    check "release carries the version asked for" test "$(value CFBundleShortVersionString)" = "${VERSION:-}"
fi
check "signature verifies" codesign --verify --strict "$app"
check "binary runs from the bundle" "$app/Contents/MacOS/NgoSen" --status

echo "$((total - fails))/$total checks passed"
[ "$fails" -eq 0 ]

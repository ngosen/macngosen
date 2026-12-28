#!/bin/bash
# Builds build/NgoSenDev.app for Apple silicon, or for Intel too, and signs it ad hoc.
#
#   tools/build.sh
#   FAULTS=1 tools/build.sh
#   UNIVERSAL=1 tools/build.sh
#   RELEASE=1 VERSION=1.0.0 tools/build.sh    build/NgoSen.app, what users install
#
# An ad-hoc signature is enough to run locally. A release is signed ad hoc too, unless
# MACNGOSEN_RELEASE_IDENTITY names a Developer ID: then with the hardened runtime notarization
# asks for. It never takes MACNGOSEN_SIGN_IDENTITY, the development identity, whose name (an
# Apple ID) would be readable in every copy downloaded.
set -euo pipefail
cd "$(dirname "$0")/.."

# The release has a name and an identifier of its own, so it installs beside the development build.
name=NgoSenDev
if [ "${RELEASE:-}" = 1 ]; then
  [ "${FAULTS:-}" = 1 ] && { echo "a build with faults is never a release" >&2; exit 2; }
  name=NgoSen
  UNIVERSAL=1
  # Panic messages of the libraries carry the paths they were built at: not the builder's home.
  export RUSTFLAGS="${RUSTFLAGS:-} --remap-path-prefix=$HOME/.cargo=cargo --remap-path-prefix=$PWD=. --remap-path-prefix=$HOME=home"
fi
app=build/$name.app
# UNIVERSAL=1 also builds for Intel and joins the two: what a release ships.
archs=(arm64)
[ "${UNIVERSAL:-}" = 1 ] && archs+=(x86_64)
bins=()
mkdir -p build
for arch in "${archs[@]}"; do
  triple=$([ "$arch" = arm64 ] && echo aarch64-apple-darwin || echo x86_64-apple-darwin)
  cargo build --release -p macngosen-field --target "$triple"
  # FAULTS=1 compiles in the deliberate defects that prove the measuring tool
  # sees them. Such a build is for a control run only and is never released.
  flags=(-Xlinker -L"$PWD/target/$triple/release")
  [ "${FAULTS:-}" = 1 ] && flags+=(-Xswiftc -DFAULTS)
  # SwiftPM does not see a changed Rust library, and would keep the executable linked to the old one.
  out=$(swift build --package-path app -c release --arch "$arch" "${flags[@]}" --show-bin-path)/NgoSen
  rm -f "$out"
  swift build --package-path app -c release --arch "$arch" "${flags[@]}"
  # Both builds leave the executable at the same path: each is kept aside.
  cp "$out" "build/NgoSen-$arch"
  bins+=("build/NgoSen-$arch")
done
bin=build/NgoSen
lipo -create "${bins[@]}" -output "$bin"
# The debugging symbols name every source file by its full path on the builder's disk.
[ "${RELEASE:-}" = 1 ] && strip -S "$bin" 2> /dev/null

rm -rf "$app"
mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources"
cp "$bin" "$app/Contents/MacOS/NgoSen"
# The description files are the development build's; a release takes its own name and version.
describe() { # source, destination
  cp "$1" "$2"
  /usr/libexec/PlistBuddy -c "Add :CFBundleIconFile string AppIcon" "$2"
  [ "${RELEASE:-}" = 1 ] || return 0
  sed -i '' -e 's/NgoSenDev/NgoSen/g' -e 's/Ngó Sen Dev/Ngó Sen/' "$2"
  /usr/libexec/PlistBuddy -c "Set :CFBundleShortVersionString ${VERSION:?a release needs VERSION}" "$2"
  /usr/libexec/PlistBuddy -c "Set :CFBundleVersion ${BUILD_NUMBER:-1}" "$2"
}
describe app/Resources/Info.plist "$app/Contents/Info.plist"
cp app/Resources/MenuIcon.tiff "$app/Contents/Resources/"
rm -rf build/AppIcon.iconset
swift tools/make-app-icon.swift app/Resources/AppIcon-source.png build/AppIcon.iconset
iconutil -c icns build/AppIcon.iconset -o "$app/Contents/Resources/AppIcon.icns"
# The word table and the names list of the core, from the checkout the library was built with,
# and their notices. They are not in this repository: the table is 12 MB.
core=$(cargo metadata --format-version 1 --filter-platform aarch64-apple-darwin |
  grep -o '"manifest_path":"[^"]*/bamboo-rs/Cargo.toml"' | head -1 | cut -d'"' -f4)
[ -n "$core" ] || { echo "the core's checkout was not found" >&2; exit 1; }
data=$(dirname "$(dirname "$core")")/data
for f in diacritics.timsen diacritics.names; do
  cp "$data/$f" "$data/$f.license" "$app/Contents/Resources/"
  [ -s "$app/Contents/Resources/$f" ] || { echo "$f is missing from the bundle" >&2; exit 1; }
done
# Lists compiled into the library: their notices go with it.
for f in english-common.txt keep-words.txt kept-misspellings.txt misspellings.tsv chat-words.txt chat-shorthand.tsv; do
  cp "$data/$f.license" "$app/Contents/Resources/"
done
# The settings window is an application of its own inside the bundle. Under the input method's
# identifier macOS would take the open window for the input method and not start the real one.
helper="$app/Contents/Helpers/NgoSenSettings.app"
mkdir -p "$helper/Contents/MacOS" "$helper/Contents/Resources"
cp "$bin" "$helper/Contents/MacOS/NgoSenSettings"
describe app/Resources/Settings-Info.plist "$helper/Contents/Info.plist"
cp app/Resources/Logo.png "$app/Contents/Resources/AppIcon.icns" "$helper/Contents/Resources/"
sign=(--force --sign "${MACNGOSEN_SIGN_IDENTITY:--}")
if [ "${RELEASE:-}" = 1 ]; then
  sign=(--force --sign "${MACNGOSEN_RELEASE_IDENTITY:--}")
  # Notarization refuses a signature without the hardened runtime and a timestamp.
  [ -n "${MACNGOSEN_RELEASE_IDENTITY:-}" ] && sign+=(--options runtime --timestamp)
fi
codesign "${sign[@]}" "$helper"
# Ad hoc by default. A fixed identity from the keychain keeps permissions the
# user granted (Accessibility) across rebuilds; it is named in the
# environment, never in the repository.
codesign "${sign[@]}" "$app"
echo "built: $app"

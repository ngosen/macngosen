#!/bin/bash
# Builds build/NgoSenDev.app for Apple silicon, or for Intel too, and signs it ad hoc.
#
#   tools/build.sh
#   FAULTS=1 tools/build.sh
#   UNIVERSAL=1 tools/build.sh
#
# An ad-hoc signature is enough to run locally. Release signing is not done here.
set -euo pipefail
cd "$(dirname "$0")/.."

app=build/NgoSenDev.app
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
  swift build --package-path app -c release --arch "$arch" "${flags[@]}"
  # Both builds leave the executable at the same path: each is kept aside.
  cp "$(swift build --package-path app -c release --arch "$arch" "${flags[@]}" --show-bin-path)/NgoSen" "build/NgoSen-$arch"
  bins+=("build/NgoSen-$arch")
done
bin=build/NgoSen
lipo -create "${bins[@]}" -output "$bin"

rm -rf "$app"
mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources"
cp "$bin" "$app/Contents/MacOS/NgoSen"
cp app/Resources/Info.plist "$app/Contents/Info.plist"
cp app/Resources/MenuIcon.tiff "$app/Contents/Resources/"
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
# The settings window is an application of its own inside the bundle. Under the input method's
# identifier macOS would take the open window for the input method and not start the real one.
helper="$app/Contents/Helpers/NgoSenSettings.app"
mkdir -p "$helper/Contents/MacOS" "$helper/Contents/Resources"
cp "$bin" "$helper/Contents/MacOS/NgoSenSettings"
cp app/Resources/Settings-Info.plist "$helper/Contents/Info.plist"
cp app/Resources/Logo.png "$helper/Contents/Resources/"
codesign --force --sign "${MACNGOSEN_SIGN_IDENTITY:--}" "$helper"
# Ad hoc by default. A fixed identity from the keychain keeps permissions the
# user granted (Accessibility) across rebuilds; it is named in the
# environment, never in the repository.
codesign --force --sign "${MACNGOSEN_SIGN_IDENTITY:--}" "$app"
echo "built: $app"

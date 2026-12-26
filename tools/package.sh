#!/bin/bash
# Makes the installer of a release from build/NgoSen.app, and the disk image that carries it.
#
#   RELEASE=1 VERSION=1.0.0 tools/build.sh && VERSION=1.0.0 tools/package.sh
#
# Signing and notarization happen only when asked for, by names from the environment:
#   MACNGOSEN_INSTALLER_IDENTITY   a "Developer ID Installer" identity in the keychain
#   MACNGOSEN_NOTARY_PROFILE       a keychain profile stored with `xcrun notarytool store-credentials`
# Neither a certificate nor a password is read from a file or written anywhere by this script.
# Without them the installer is for testing only: macOS refuses it on other machines.
set -euo pipefail
cd "$(dirname "$0")/.."

app=build/NgoSen.app
version=${VERSION:?package: VERSION is needed}
[ -d "$app" ] || { echo "package: $app is missing, run RELEASE=1 tools/build.sh" >&2; exit 2; }
id=$(/usr/libexec/PlistBuddy -c "Print :CFBundleIdentifier" "$app/Contents/Info.plist")
[ "$(/usr/libexec/PlistBuddy -c "Print :CFBundleShortVersionString" "$app/Contents/Info.plist")" = "$version" ] ||
  { echo "package: $app is not version $version" >&2; exit 2; }

work=build/package
pkg=build/NgoSen-$version.pkg
rm -rf "$work" "$pkg"
mkdir -p "$work/root/Library/Input Methods" "$work/scripts"
ditto --noextattr --noqtn "$app" "$work/root/Library/Input Methods/NgoSen.app"
codesign --verify --strict "$work/root/Library/Input Methods/NgoSen.app"

# Without this the installer may write over a copy of the bundle it finds elsewhere on the disk.
pkgbuild --analyze --root "$work/root" "$work/components.plist" > /dev/null
/usr/libexec/PlistBuddy -c "Set :0:BundleIsRelocatable false" "$work/components.plist" 2> /dev/null ||
  /usr/libexec/PlistBuddy -c "Add :0:BundleIsRelocatable bool false" "$work/components.plist"

# Runs as root after the copy. It only asks macOS to list the input source, from the user's
# own session. A registration made while the installer runs was gone a minute later at both
# real installs, and one made after the installer had ended held every time; why is not known.
# So it registers at once and again after the installer is done. Switching the source on by
# program does nothing on macOS 27 (the call reports success), so that stays with the user.
cp tools/release/postinstall "$work/scripts/postinstall"
chmod 755 "$work/scripts/postinstall"

# Expanded below in the form bash 3.2, the one macOS ships, accepts for an empty list.
sign=()
[ -n "${MACNGOSEN_INSTALLER_IDENTITY:-}" ] && sign=(--sign "$MACNGOSEN_INSTALLER_IDENTITY" --timestamp)
# The ._ entries the payload lists are how an installer carries extended attributes (here the one
# macOS puts on everything made in this folder): they are attributes again once installed.
pkgbuild --root "$work/root" --component-plist "$work/components.plist" --scripts "$work/scripts" \
  --identifier "$id.pkg" --version "$version" --install-location / ${sign[@]+"${sign[@]}"} "$pkg" > /dev/null
echo "made: $pkg"

if [ -z "${MACNGOSEN_INSTALLER_IDENTITY:-}" ]; then
  echo "package: not signed: macOS asks the user to allow it in System Settings"
elif [ -z "${MACNGOSEN_NOTARY_PROFILE:-}" ]; then
  echo "package: signed but not notarized: macOS will warn on other machines"
else
  xcrun notarytool submit "$pkg" --keychain-profile "$MACNGOSEN_NOTARY_PROFILE" --wait
  xcrun stapler staple "$pkg"
  echo "notarized: $pkg"
fi

# The disk image people download: the installer and how to open it.
dmg=build/NgoSen-$version.dmg
rm -rf "$work/dmg" "$dmg"
mkdir -p "$work/dmg"
cp "$pkg" "$work/dmg/Cài Ngó Sen.pkg"
cp tools/release/DOC-TRUOC.txt "$work/dmg/Đọc trước.txt"
icon=$app/Contents/Resources/AppIcon.icns
swift tools/set-icon.swift "$icon" "$work/dmg/Cài Ngó Sen.pkg"
# A volume takes its icon only once mounted, so the image is made writable first. The downloaded
# file itself cannot carry one: its icon would be an attribute, which a download loses.
hdiutil create -quiet -volname "Ngó Sen $version" -srcfolder "$work/dmg" -format UDRW -fs HFS+ "$work/rw.dmg"
volume=$PWD/$work/volume
mkdir -p "$volume"
hdiutil attach -quiet -nobrowse -noautoopen -mountpoint "$volume" "$work/rw.dmg"
trap 'hdiutil detach -quiet "$volume" || true' EXIT
cp "$icon" "$volume/.VolumeIcon.icns"
xcrun SetFile -a C "$volume"
hdiutil detach -quiet "$volume"
trap - EXIT
hdiutil convert -quiet "$work/rw.dmg" -format UDZO -o "$dmg"
echo "made: $dmg"

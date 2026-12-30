#!/bin/sh
# Put Titan.app in a disk image whose window shows where to drag it.
# Usage: make-dmg.sh <Titan.app> <out.dmg>
# The look of the window is in scripts/dmg. Finder is not used and nothing appears on the screen.
set -eu
[ $# = 2 ] || { echo "Usage: $0 <Titan.app> <out.dmg>" >&2; exit 1; }
art="$(cd "$(dirname "$0")" && pwd)/dmg"
app="$1"
dmg="$2"
name="Titan"

work=$(mktemp -d /private/tmp/titan-dmg.XXXXXX)
mount="$work/mount"
eject() {
    [ -d "$mount" ] || return 0
    # Spotlight may still be reading.
    hdiutil detach -quiet "$mount" || { sleep 3; hdiutil detach -quiet -force "$mount"; }
    rmdir "$mount"
}
trap 'eject || true; rm -rf "$work"' EXIT

mkdir -p "$work/files/.background"
chmod 755 "$work/files"
ditto "$app" "$work/files/Titan.app"
ln -s /Applications "$work/files/Applications"
cp "$art/background.tiff" "$work/files/.background/background.tiff"
cp "$app/Contents/Resources/Titan.icns" "$work/files/.VolumeIcon.icns"

# The window refers to the picture by the numbers that the volume gave to it, so it is made on the mounted image.
room=$(($(du -sm "$work/files" | cut -f1) + 20))
hdiutil create -quiet -volname "$name" -srcfolder "$work/files" -size "${room}m" -format UDRW "$work/open.dmg"
mkdir "$mount"
hdiutil attach -quiet -nobrowse -noautoopen -mountpoint "$mount" "$work/open.dmg"
PYTHONDONTWRITEBYTECODE=1 python3 "$art/window.py" "$mount" "$name"
# The flag that says that the volume has its own icon.
xattr -wx com.apple.FinderInfo "$(printf '%016d0400%044d' 0 0)" "$mount"
rm -rf "$mount/.fseventsd" "$mount/.Trashes"
eject

hdiutil convert -quiet "$work/open.dmg" -format UDZO -imagekey zlib-level=9 -o "$work/done.dmg"
mv -f "$work/done.dmg" "$dmg"

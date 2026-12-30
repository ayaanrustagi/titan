#!/bin/sh
# Makes every picture of the MacBook's display. Usage: make.sh <photo.jpg> <folder for work>
# Nothing appears on the screen: the tool draws hidden windows straight into images.
set -e
photo="$1"; work="$2"; here="$(cd "$(dirname "$0")" && pwd)"; target="$here/../../site-src/screen"
mkdir -p "$work/raw" "$target/art"
"$here/build.sh" "$work/tool"
python3 "$here/wallpaper.py" "$photo" "$work/raw"
for theme in RegularLight RegularDark ClearLight TintedLight; do
  "$work/tool" "$work/raw" icon $theme -AppleIconAppearanceTheme $theme
done
"$work/tool" "$work/raw" marks
"$work/tool" "$work/raw" agent
"$work/tool" "$work/raw" light -AppleIconAppearanceTheme RegularLight
"$work/tool" "$work/raw" dark -AppleIconAppearanceTheme RegularDark
python3 "$here/pack.py" "$work/raw" "$target/art" "$target/layout.js"

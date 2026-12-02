#!/bin/bash
# Make dist/macos/TurboDM.app and TurboDM-<version>-macos-<arch>.dmg (after `cargo build
# --release` and tools/build-extension.sh, with Homebrew's gtk4, librsvg and dylibbundler):
# the program, the GTK libraries it uses (Contents/Frameworks), GTK's data and image loaders
# (Contents/Resources, found by src/main.rs use_app_bundle) and the browser extension.
#   packaging/macos/bundle.sh arm64 14.0
set -euo pipefail
cd "$(dirname "$0")/../.."
ARCH=${1:-$(uname -m)}
MIN_MACOS=${2:-14.0}
VERSION=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)
BREW=$(brew --prefix)
OUT=dist/macos
APP=$OUT/TurboDM.app
C=$APP/Contents
rm -rf "$OUT"
mkdir -p "$C/MacOS" "$C/Frameworks" "$C/Resources/share/glib-2.0/schemas" "$C/Resources/share/icons/hicolor" \
         "$C/Resources/lib/gdk-pixbuf-2.0/loaders" "$C/Resources/extension"

cp target/release/turbodm "$C/MacOS/"
sed -e "s/@VERSION@/$VERSION/g" -e "s/@MIN_MACOS@/$MIN_MACOS/g" packaging/macos/Info.plist > "$C/Info.plist"

# the icon
ICONSET=$OUT/turbodm.iconset
mkdir -p "$ICONSET"
for size in 16 32 128 256 512; do
    rsvg-convert -w $size -h $size data/turbodm.svg -o "$ICONSET/icon_${size}x${size}.png"
    rsvg-convert -w $((size * 2)) -h $((size * 2)) data/turbodm.svg -o "$ICONSET/icon_${size}x${size}@2x.png"
done
iconutil -c icns "$ICONSET" -o "$C/Resources/turbodm.icns"
rm -rf "$ICONSET"

# GTK's settings schemas (the file chooser's) and the icon theme base
cp "$BREW/share/glib-2.0/schemas/"*.xml "$C/Resources/share/glib-2.0/schemas/"
glib-compile-schemas "$C/Resources/share/glib-2.0/schemas"
cp "$BREW/share/icons/hicolor/index.theme" "$C/Resources/share/icons/hicolor/"

# image loaders (SVG for the icons): their list names them by full path, put in at start
LOADERS=$BREW/lib/gdk-pixbuf-2.0/2.10.0/loaders
loaders=$(find -L "$LOADERS" -name '*.so' -o -name '*.dylib' | sort)
for loader in $loaders; do cp -L "$loader" "$C/Resources/lib/gdk-pixbuf-2.0/loaders/"; done
# shellcheck disable=SC2086
gdk-pixbuf-query-loaders $loaders | grep -v '^#' \
    | sed -E 's#"[^"]*/([^/"]+\.(so|dylib))"#"@RESOURCES@/lib/gdk-pixbuf-2.0/loaders/\1"#' \
    > "$C/Resources/lib/gdk-pixbuf-2.0/loaders.cache.in"
grep -q '@RESOURCES@' "$C/Resources/lib/gdk-pixbuf-2.0/loaders.cache.in"

# the libraries, from Homebrew into the app (the loaders are loaded by the program: the same path)
fix=(-x "$C/MacOS/turbodm")
for loader in "$C/Resources/lib/gdk-pixbuf-2.0/loaders/"*; do fix+=(-x "$loader"); done
dylibbundler -of -b "${fix[@]}" -d "$C/Frameworks" -p @executable_path/../Frameworks/ -s "$BREW/lib"
for loader in "$C/Resources/lib/gdk-pixbuf-2.0/loaders/"*; do
    install_name_tool -id "@executable_path/../Resources/lib/gdk-pixbuf-2.0/loaders/$(basename "$loader")" "$loader"
    codesign --force --sign - "$loader"
done
if otool -L "$C/MacOS/turbodm" "$C/Frameworks/"* "$C/Resources/lib/gdk-pixbuf-2.0/loaders/"* \
        | grep -E "^\s+($BREW|/usr/local|/opt/homebrew)/"; then
    echo "error: libraries still used from Homebrew (above)" >&2
    exit 1
fi

cp -r dist/chrome dist/firefox "$C/Resources/extension/"
[ -f dist/turbodm-firefox.xpi ] && cp dist/turbodm-firefox.xpi "$C/Resources/extension/"

# not signed with a Developer ID: signed ad hoc, which Apple silicon requires to run at all
codesign --force --deep --sign - "$APP"
codesign --verify --deep --strict "$APP"

STAGE=$OUT/dmg
mkdir -p "$STAGE"
cp -R "$APP" "$STAGE/"
ln -s /Applications "$STAGE/Applications"
hdiutil create -volname "TurboDM $VERSION" -srcfolder "$STAGE" -fs HFS+ -format UDZO -ov \
    "$OUT/TurboDM-$VERSION-macos-$ARCH.dmg"
rm -rf "$STAGE"
echo "bundled $APP ($(du -sh "$APP" | cut -f1)) and $OUT/TurboDM-$VERSION-macos-$ARCH.dmg"

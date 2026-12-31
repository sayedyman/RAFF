#!/bin/sh
# Build the Raff AppImage: assemble dist/Raff.AppDir from a built raff binary and
# pack it with appimagetool.
#
#   packaging/raff/build-appimage.sh [BINARY] [OUTPUT]
#
# BINARY defaults to target/release/pdfcraft (installed as raff) (build it first, with
# CRAFT_I18N_DIR and CRAFT_I18N_REQUIRED=1 so Arabic is included); OUTPUT
# defaults to dist/Raff-x86_64.AppImage. Nothing is published: releasing is a
# separate, manual step.
#
# The OCR models are part of the package. They are fetched, SHA-256-verified,
# into assets/models/ by `cargo xtask models` (git-ignored, CC-BY-SA-4.0 with
# attribution) and installed at usr/share/pdfcraft/models/, one of the layouts
# the recogniser searches beside the executable (crates/ocr Models::dirs_beside_exe).
# Without them Scan & OCR reports the models are not installed and cannot run.
set -eu

ROOT="$(cd "$(dirname "$0")/../.." && pwd)"
BINARY="${1:-$ROOT/target/release/pdfcraft}"
OUTPUT="${2:-$ROOT/dist/Raff-x86_64.AppImage}"
APPDIR="$ROOT/dist/Raff.AppDir"
MODELS="$ROOT/assets/models"

if [ ! -x "$BINARY" ]; then
    echo "error: no raff binary at $BINARY" >&2
    echo "Build it first: CRAFT_I18N_DIR=\$HOME/workspace/craft-i18n CRAFT_I18N_REQUIRED=1 cargo build --release -p pdfcraft" >&2
    exit 1
fi

if [ ! -f "$MODELS/text-detection.onnx" ] || [ ! -f "$MODELS/text-recognition.onnx" ]; then
    echo "Fetching the OCR models (cargo xtask models)..."
    (cd "$ROOT" && cargo run -q -p xtask -- models)
fi
for f in text-detection.onnx text-recognition.onnx ATTRIBUTION.txt; do
    if [ ! -f "$MODELS/$f" ]; then
        echo "error: $MODELS/$f is missing; OCR would not work in the AppImage" >&2
        exit 1
    fi
done

echo "Assembling $APPDIR"
rm -rf "$APPDIR"
mkdir -p "$APPDIR/usr/bin" \
    "$APPDIR/usr/share/applications" \
    "$APPDIR/usr/share/pdfcraft/models"
cp "$BINARY" "$APPDIR/usr/bin/raff"
chmod +x "$APPDIR/usr/bin/raff"
# Strip symbols: a much smaller AppImage to download (delta patches too).
strip "$APPDIR/usr/bin/raff" 2>/dev/null || true
cp "$MODELS/text-detection.onnx" "$MODELS/text-recognition.onnx" \
    "$MODELS/ATTRIBUTION.txt" "$APPDIR/usr/share/pdfcraft/models/"
for licence in "$MODELS"/*.LICENCE.txt; do
    [ -f "$licence" ] && cp "$licence" "$APPDIR/usr/share/pdfcraft/models/"
done
cp "$ROOT/packaging/raff/online.sayedportfolio.raff.desktop" \
    "$APPDIR/usr/share/applications/"
cp "$ROOT/packaging/raff/online.sayedportfolio.raff.desktop" "$APPDIR/"
for size in 32 48 64 128 256 512; do
    dir="$APPDIR/usr/share/icons/hicolor/${size}x${size}/apps"
    mkdir -p "$dir"
    cp "$ROOT/assets/raff/raff-icon-${size}.png" "$dir/online.sayedportfolio.raff.png"
    cp "$ROOT/assets/raff/raff-icon-${size}.png" "$dir/raff.png"
done
cp "$ROOT/assets/raff/raff-icon-256.png" "$APPDIR/online.sayedportfolio.raff.png"
cp "$ROOT/assets/raff/raff-icon-256.png" "$APPDIR/.DirIcon"
cat > "$APPDIR/AppRun" <<'EOF'
#!/bin/sh
HERE="$(dirname "$(readlink -f "$0")")"
exec "$HERE/usr/bin/raff" "$@"
EOF
chmod +x "$APPDIR/AppRun"

APPIMAGETOOL=""
if [ -x "$ROOT/dist/tools/appimagetool-x86_64.AppImage" ]; then
    APPIMAGETOOL="$ROOT/dist/tools/appimagetool-x86_64.AppImage"
elif command -v appimagetool >/dev/null 2>&1; then
    APPIMAGETOOL="$(command -v appimagetool)"
fi
if [ -z "$APPIMAGETOOL" ]; then
    echo "AppDir assembled at $APPDIR (with OCR models), but no appimagetool found" >&2
    echo "to pack $OUTPUT. Put appimagetool-x86_64.AppImage in dist/tools/ or on PATH." >&2
    exit 1
fi

echo "Packing $OUTPUT"
ARCH=x86_64 "$APPIMAGETOOL" --appimage-extract-and-run "$APPDIR" "$OUTPUT"
echo "Done: $OUTPUT"

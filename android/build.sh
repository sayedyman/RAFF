#!/bin/bash
set -e
cd "$(dirname "$0")"
export JAVA_HOME="$PWD/tools/jdk"
export PATH="$JAVA_HOME/bin:$PATH"
BT="$PWD/tools/sdk/build-tools/34.0.0"
ANDROID_JAR="$PWD/tools/sdk/platforms/android-34/android.jar"
SRC=app/src/main
OUT=build
rm -rf "$OUT"
mkdir -p "$OUT/compiled_res" "$OUT/gen" "$OUT/classes" "$OUT/dex"

# resources
find "$SRC/res" -type f | while read -r f; do
  "$BT/aapt2" compile -o "$OUT/compiled_res" "$f"
done
"$BT/aapt2" link -o "$OUT/unsigned.apk" \
  -I "$ANDROID_JAR" \
  --manifest "$SRC/AndroidManifest.xml" \
  -A "$SRC/assets" \
  --java "$OUT/gen" \
  "$OUT"/compiled_res/*.flat

# java
find "$SRC/java" "$OUT/gen" -name "*.java" > "$OUT/sources.txt"
"$JAVA_HOME/bin/javac" -source 8 -target 8 -bootclasspath "$ANDROID_JAR" \
  -d "$OUT/classes" @"$OUT/sources.txt" 2>/dev/null || \
"$JAVA_HOME/bin/javac" --release 8 -cp "$ANDROID_JAR" \
  -d "$OUT/classes" @"$OUT/sources.txt"

# dex
"$BT/d8" --lib "$ANDROID_JAR" --min-api 26 --output "$OUT/dex" \
  $(find "$OUT/classes" -name "*.class")

# add dex to apk
cd "$OUT/dex" && zip -q ../unsigned.apk classes.dex && cd ../..

# align + sign (debug key, generated once)
"$BT/zipalign" -f 4 "$OUT/unsigned.apk" "$OUT/aligned.apk"
if [ ! -f debug.keystore ]; then
  "$JAVA_HOME/bin/keytool" -genkeypair -keystore debug.keystore \
    -alias raff -keyalg RSA -keysize 2048 -validity 10000 \
    -storepass raffraff -keypass raffraff \
    -dname "CN=Raff, O=Sayed Elghanam, C=EG" >/dev/null 2>&1
fi
"$BT/apksigner" sign --ks debug.keystore --ks-pass pass:raffraff \
  --key-pass pass:raffraff --out raff-android.apk "$OUT/aligned.apk"
"$BT/apksigner" verify --verbose raff-android.apk | head -5
"$BT/aapt2" dump badging raff-android.apk | head -8
ls -lh raff-android.apk

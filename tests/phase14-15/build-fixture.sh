#!/usr/bin/env bash
set -euo pipefail
here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
root="$(cd "$here/../.." && pwd)"
sdk="${ANDROID_HOME:-/usr/local/share/android-commandlinetools}"
tools="$sdk/build-tools/34.0.0"
platform="$sdk/platforms/android-34/android.jar"
out="$root/target/phase14-15/fixture"
mkdir -p "$out/dex"
classes="$(mktemp -d "$out/classes.XXXXXXXX")"
trap 'rm -rf "$classes"' EXIT

"$tools/aapt2" link --manifest "$here/AndroidManifest.xml" -I "$platform" -o "$out/unsigned.apk"
javac --release 8 -Xlint:-options -classpath "$platform" -d "$classes" "$here/FixtureActivity.java"
jar cf "$out/classes.jar" -C "$classes" .
"$tools/d8" --min-api 28 --lib "$platform" --output "$out/dex" "$out/classes.jar"
(cd "$out/dex" && zip -q -j ../unsigned.apk classes.dex)
if [[ ! -f "$out/debug.keystore" ]]; then
  keytool -genkeypair -keystore "$out/debug.keystore" -storepass android -keypass android \
    -alias box-fixture -dname 'CN=Local Box Remote Test' -keyalg RSA -keysize 2048 -validity 365
fi
"$tools/apksigner" sign --ks "$out/debug.keystore" --ks-pass pass:android \
  --out "$out/fixture.apk" "$out/unsigned.apk"

#!/usr/bin/env bash
# Build the Android package (docs/android.md): the Rust library with cargo, then the activity,
# resources and signature with the Android SDK's own tools. No Gradle: there is nothing to resolve.
#
#   packaging/android/build.sh [--abi arm64|x86_64] [--profile release|dev]
#
#   arm64    phones and tablets (the released package, and the default)
#   x86_64   emulators and Chromebooks
#
# Needs ANDROID_HOME with a platform, build-tools and an NDK (ANDROID_NDK_HOME, or the newest one
# installed), a JDK, the Rust target, and the network (the text recognition models). CRAFT_FONTS_DIR and CRAFT_I18N_DIR as for every build.
#
# Signing: ANDROID_KEYSTORE (a file), ANDROID_KEYSTORE_PASSWORD and ANDROID_KEY_ALIAS. Android
# installs an update only when it is signed with the same key as the installed copy, so every
# release needs the one key. Without them the package gets a key made on the spot and
# `-testkey` in its name: it installs for testing and must never be released.
set -euo pipefail
# shellcheck source=packaging/env.sh
. "$(dirname "$0")/../env.sh"
cd "$ROOT"

abi=arm64 profile=release
while [[ $# -gt 0 ]]; do
  case "$1" in
    --abi) abi="$2"; shift 2 ;;
    --profile) profile="$2"; shift 2 ;;
    *) echo "error: unknown option $1" >&2; exit 2 ;;
  esac
done
case "$abi" in
  arm64) target=aarch64-linux-android folder=arm64-v8a ;;
  x86_64) target=x86_64-linux-android folder=x86_64 ;;
  *) echo "error: --abi is arm64 or x86_64, not $abi" >&2; exit 2 ;;
esac

newest() { # the newest of the versions in a folder of the SDK
  find "$1" -mindepth 1 -maxdepth 1 -printf '%f\n' 2>/dev/null | sort -V | tail -n1
}
: "${ANDROID_HOME:?set ANDROID_HOME to the Android SDK}"
ndk="${ANDROID_NDK_HOME:-$ANDROID_HOME/ndk/$(newest "$ANDROID_HOME/ndk")}"
tools="$ANDROID_HOME/build-tools/$(newest "$ANDROID_HOME/build-tools")"
app=apps/panopage-android
min_sdk="$(sed -n 's/.*minSdkVersion="\([0-9]*\)".*/\1/p' "$app/AndroidManifest.xml")"
sdk="$(sed -n 's/.*targetSdkVersion="\([0-9]*\)".*/\1/p' "$app/AndroidManifest.xml")"
platform="$ANDROID_HOME/platforms/android-$sdk/android.jar"
for needed in "$ndk/toolchains/llvm" "$tools/aapt2" "$platform"; do
  [[ -e "$needed" ]] || { echo "error: the Android SDK has no $needed" >&2; exit 1; }
done

# The library.
bin="$(echo "$ndk"/toolchains/llvm/prebuilt/*/bin)"
name="$(tr '[:lower:]-' '[:upper:]_' <<<"$target")"
export "CARGO_TARGET_${name}_LINKER=$bin/$target$min_sdk-clang"
export "CC_${target//-/_}=$bin/$target$min_sdk-clang" "CXX_${target//-/_}=$bin/$target$min_sdk-clang++" "AR_${target//-/_}=$bin/llvm-ar"
# 16 KB pages: Android 15 devices may use them, and app stores ask for it.
export "CARGO_TARGET_${name}_RUSTFLAGS=-C link-arg=-Wl,-z,max-page-size=16384"
cargo build --locked -p panopage-android --target "$target" --profile "$profile"
out="${CARGO_TARGET_DIR:-$ROOT/target}/$target"
case "$profile" in dev) lib="$out/debug/libpanopage.so" ;; *) lib="$out/$profile/libpanopage.so" ;; esac

# The package. A fresh folder each time, so nothing of an earlier build gets in.
work="$(mktemp -d)"
trap 'rm -rf -- "${work:?}"' EXIT
mkdir -p "$work/classes" "$work/package/lib/$folder" "$DIST"
stage_models "$work/package/assets/models"
# The icon as pictures, for Android before 8, which has no adaptive icons.
cp -r "$app/res" "$work/res"
for size in mdpi:48 xhdpi:128 xxxhdpi:256; do
  mkdir -p "$work/res/mipmap-${size%:*}"
  cp "assets/app-icon/hicolor/${size#*:}x${size#*:}/apps/com.panoramascholarly.psgpdf.png" "$work/res/mipmap-${size%:*}/icon.png"
done
"$bin/llvm-strip" --strip-unneeded -o "$work/package/lib/$folder/libpanopage.so" "$lib"
# Android compares versions by one number. X.Y.Z-beta.N comes before X.Y.Z, after every X.Y.(Z-1).
if [[ ! "$VERSION" =~ ^([0-9]+)\.([0-9]+)\.([0-9]+)(-beta\.([0-9]+))?$ ]]; then
  echo "error: no Android version number for $VERSION" >&2
  exit 1
fi
beta="${BASH_REMATCH[5]:-9999}"
if ((beta > 9998)) && [[ -n "${BASH_REMATCH[4]}" ]]; then echo "error: beta $beta is too high" >&2; exit 1; fi
code=$((BASH_REMATCH[1] * 100000000 + BASH_REMATCH[2] * 1000000 + BASH_REMATCH[3] * 10000 + beta))
"$tools/aapt2" compile --dir "$work/res" -o "$work/res.zip"
# A package with the test key is debuggable, which is what the emulator test needs.
debug=(--debug-mode)
if [[ -n "${ANDROID_KEYSTORE:-}" ]]; then debug=(); fi
"$tools/aapt2" link "${debug[@]}" --manifest "$app/AndroidManifest.xml" -I "$platform" --version-code "$code" --version-name "$VERSION" \
  -o "$work/panopage.apk" "$work/res.zip"
find "$app/java" -name '*.java' -print0 | xargs -0 javac -Xlint:all,-options -Werror -source 17 -target 17 -classpath "$platform" -d "$work/classes"
find "$work/classes" -name '*.class' -print0 | xargs -0 "$tools/d8" --release --min-api "$min_sdk" --lib "$platform" --output "$work/package"
(cd "$work/package" && zip -q -r "$work/panopage.apk" classes.dex lib assets)
"$tools/zipalign" -f -P 16 4 "$work/panopage.apk" "$work/aligned.apk"

apk="$DIST/psg-pdf-$VERSION-android-$abi.apk"
if [[ -n "${ANDROID_KEYSTORE:-}" ]]; then
  : "${ANDROID_KEYSTORE_PASSWORD:?}" "${ANDROID_KEY_ALIAS:?}"
  keystore="$ANDROID_KEYSTORE"
else
  apk="${apk%.apk}-testkey.apk"
  keystore="$RUNNER_TEMP/test.keystore" ANDROID_KEY_ALIAS=test
  export ANDROID_KEYSTORE_PASSWORD=testing
  [[ -e "$keystore" ]] || keytool -genkeypair -keystore "$keystore" -storepass:env ANDROID_KEYSTORE_PASSWORD -alias test -keyalg RSA -keysize 2048 \
    -validity 10000 -dname "CN=Panopage test build" 2>/dev/null
fi
"$tools/apksigner" sign --v4-signing-enabled false --ks "$keystore" --ks-key-alias "$ANDROID_KEY_ALIAS" --ks-pass env:ANDROID_KEYSTORE_PASSWORD --out "$apk" "$work/aligned.apk"
"$tools/apksigner" verify --min-sdk-version "$min_sdk" "$apk"
echo "$apk ($(du -h "$apk" | cut -f1))"

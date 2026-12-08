#!/bin/sh
set -eu

cd "$(dirname "$0")/.."
sdk=${ANDROID_HOME:-${ANDROID_SDK_ROOT:?Set ANDROID_HOME to the Android SDK}}
build_tools="$sdk/build-tools/${ANDROID_BUILD_TOOLS_VERSION:-36.0.0}"
platform="$sdk/platforms/android-36/android.jar"
profile=${ANDROID_PROFILE:-release}

if [ "$#" -eq 0 ]; then
    set -- arm64-v8a x86_64
fi
for abi do
    shift
    set -- "$@" --target "$abi"
done

mkdir -p dist
stage=$(mktemp -d "$(pwd)/dist/.android.XXXXXX")
trap 'rm -rf "$stage"' EXIT
(
    cd i-cast-fireball
    cargo ndk --platform 26 --output-dir "$stage/lib" \
        "$@" build --locked --lib --profile "$profile"
)

"$build_tools/aapt2" link -o "$stage/unsigned.apk" -I "$platform" \
    --manifest i-cast-fireball/android/AndroidManifest.xml \
    --min-sdk-version 26 --target-sdk-version 36 -A assets
(cd "$stage" && zip -q -0 -r unsigned.apk lib)
"$build_tools/zipalign" -P 16 -f 4 "$stage/unsigned.apk" "$stage/aligned.apk"

keystore=dist/.android-debug.keystore
(
    flock 9
    if [ ! -f "$keystore" ]; then
        keytool -genkeypair -keystore "$keystore" -storetype PKCS12 \
            -storepass android -alias androiddebugkey -keyalg RSA -keysize 2048 \
            -validity 10000 -dname 'CN=Android Debug,O=Android,C=US'
    fi
) 9<dist
"$build_tools/apksigner" sign --ks "$keystore" --ks-pass pass:android \
    --v4-signing-enabled false --out "$stage/i-cast-fireball-android.apk" "$stage/aligned.apk"
"$build_tools/apksigner" verify "$stage/i-cast-fireball-android.apk"
mv "$stage/i-cast-fireball-android.apk" dist/

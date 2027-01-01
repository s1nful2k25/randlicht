#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
sdk=${ANDROID_HOME:?Set ANDROID_HOME}
bt="$sdk/build-tools/35.0.0"
jar="$sdk/platforms/android-35/android.jar"
clang="$sdk/ndk/27.3.13750724/toolchains/llvm/prebuilt/linux-x86_64/bin/clang"
mkdir -p tv/out
out=$(mktemp -d "$PWD/tv/out/build.XXXXXXXX")
mkdir -p "$out"/{assets,classes,dex,gen,res/drawable-nodpi,res/xml}
cp tv/ms2130.xml "$out/res/xml/"
fetch(){
  git init -q "$out/$1"
  git -C "$out/$1" fetch -q --depth=1 "https://github.com/$1/$1.git" "$2"
  git -C "$out/$1" checkout -q --detach FETCH_HEAD
  test "$(git -C "$out/$1" rev-parse HEAD)" = "$2"
}
fetch libusb a61afe5f75d969c4561a1d0ad753aa23cee6329a
fetch libuvc e0ecfb897c030c797ddf191b97854f31da4202db
usb="$out/libusb"
uvc="$out/libuvc"
git -C "$usb" archive --prefix=libusb/ --format=tar.gz HEAD > tv/out/libusb-source.tar.gz
cp "$usb/COPYING" "$out/assets/libusb-LGPL.txt"
cp "$uvc/LICENSE.txt" "$out/assets/libuvc-license.txt"
cp NOTICE.txt "$out/assets/"
sed 's/@libuvc_VERSION_MAJOR@/0/g;s/@libuvc_VERSION_MINOR@/0/g;s/@libuvc_VERSION_PATCH@/10/g;s/@libuvc_VERSION@/0.0.10/g;/cmakedefine/d' \
  "$uvc/include/libuvc/libuvc_config.h.in" > "$uvc/include/libuvc/libuvc_config.h"

native(){
  local libs="$out/lib/$1" target="$2"
  mkdir -p "$libs"
  CARGO_TARGET_DIR="$out/target" cargo build --manifest-path tv/Cargo.toml --release --locked --target "$target"
  local flags=(--target="${3}26" -std=gnu11 -Os -fPIC -shared -ffunction-sections -fdata-sections
    -Wl,--gc-sections,-z,max-page-size=16384,--no-undefined,-s -I"$usb/libusb" -pthread)
  "$clang" "${flags[@]}" -I"$usb/android" -I"$usb/libusb/os" -fvisibility=hidden \
    "$usb"/libusb/{core,descriptor,hotplug,io,sync,strerror,os/linux_usbfs,os/events_posix,os/threads_posix,os/linux_netlink}.c \
    -llog -Wl,-soname,libusb.so -o "$libs/libusb.so"
  "$clang" "${flags[@]}" -I"$uvc/include" tv/bridge.c \
    "$uvc"/src/{ctrl,ctrl-gen,device,diag,frame,init,stream,misc}.c \
    "$out/target/$target/release/librandlicht_tv.a" -L"$libs" -lusb -llog -landroid -ldl -lm -latomic \
    -Wl,--exclude-libs,ALL,-soname,librandlicht.so -o "$libs/librandlicht.so"
}
native arm64-v8a aarch64-linux-android aarch64-linux-android
native armeabi-v7a armv7-linux-androideabi armv7a-linux-androideabi

version=$(python3 -c 'import tomllib; print(tomllib.load(open("Cargo.toml","rb"))["package"]["version"])')
IFS=. read -r major minor patch <<< "${version%%[-+]*}"
code=$((major*1000000+minor*1000+patch))
java -Djava.awt.headless=true tv/Artwork.java "$out/res/drawable-nodpi"
"$bt/aapt2" compile --dir "$out/res" -o "$out/resources.zip"
"$bt/aapt2" link -I "$jar" --manifest tv/AndroidManifest.xml --java "$out/gen" -A "$out/assets" \
  --version-name "$version" --version-code "$code" -o "$out/base.apk" "$out/resources.zip"
javac --release 8 -classpath "$jar" -encoding UTF-8 -d "$out/classes" \
  tv/src/*.java "$out/gen/io/github/s1nful2k25/randlicht/R.java"
jar cf "$out/classes.jar" -C "$out/classes" .
"$bt/d8" --release --min-api 26 --lib "$jar" --output "$out/dex" "$out/classes.jar"
cp "$out/dex/classes.dex" "$out/"
(cd "$out" && zip -qr base.apk classes.dex lib)
"$bt/zipalign" -P 16 -f 4 "$out/base.apk" tv/out/unsigned.apk
"$bt/aapt" dump badging tv/out/unsigned.apk

#!/bin/bash
# Builds the rooms' library for phones and puts it where the app looks for it:
#   Android/room/build.sh [arm64-v8a armeabi-v7a x86_64]
# Needs rustup's Android targets and an NDK (ANDROID_NDK_HOME, or the newest one in the SDK).
# Without it the app still builds, only without watching together.
set -e
cd "$(dirname "$0")"
ndk=${ANDROID_NDK_HOME:-$(ls -d "${ANDROID_HOME:-$HOME/Android/Sdk}"/ndk/* | sort -V | tail -n1)}
bin=$(echo "$ndk"/toolchains/llvm/prebuilt/*/bin)
out=../StreamTube-Android/app/src/main/jniLibs
for abi in "${@:-arm64-v8a}"; do
  case $abi in
    arm64-v8a) target=aarch64-linux-android; cc=aarch64-linux-android26-clang ;;
    armeabi-v7a) target=armv7-linux-androideabi; cc=armv7a-linux-androideabi26-clang ;;
    x86_64) target=x86_64-linux-android; cc=x86_64-linux-android26-clang ;;
    *) echo "unknown: $abi"; exit 1 ;;
  esac
  up=$(echo $target | tr a-z- A-Z_)
  # newer phones load memory in pages of 16 KB
  export "CARGO_TARGET_${up}_LINKER=$bin/$cc" "CARGO_TARGET_${up}_RUSTFLAGS=-C link-arg=-Wl,-z,max-page-size=16384" "CC_${target//-/_}=$bin/$cc" "AR_${target//-/_}=$bin/llvm-ar"
  cargo ${RUST:+"+$RUST"} build --release --locked --target $target ${JOBS:+-j $JOBS}
  mkdir -p "$out/$abi"
  cp target/$target/release/libiruka_room.so "$out/$abi/"
  ls -l "$out/$abi/libiruka_room.so"
done

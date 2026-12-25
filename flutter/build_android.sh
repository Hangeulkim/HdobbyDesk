#!/usr/bin/env bash

MODE=${MODE:=release}
$ANDROID_NDK_HOME/toolchains/aarch64-linux-android-4.9/prebuilt/linux-x86_64/bin/aarch64-linux-android-strip android/app/src/main/jniLibs/arm64-v8a/*
build_android() {
    local format="$1" symbols="$2"
    shift 2
    if [[ "$MODE" == release ]]; then
        set -- "$@" --obfuscate "--split-debug-info=build/private-symbols/$symbols"
    fi
    flutter build "$format" --target-platform android-arm64,android-arm "--$MODE" "$@"
}
build_android apk apk || exit 1
build_android apk apk-split --split-per-abi || exit 1
build_android appbundle aab || exit 1

# build in linux
# $ANDROID_NDK/toolchains/aarch64-linux-android-4.9/prebuilt/linux-x86_64/bin/aarch64-linux-android-strip android/app/src/main/jniLibs/arm64-v8a/*

#!/bin/sh
# 构建 Android aarch64 版 webui
set -e
NDK=${ANDROID_NDK_HOME:-$HOME/Android/Sdk/ndk/28.2.13676358}
export PATH="$HOME/.cargo/bin:$NDK/toolchains/llvm/prebuilt/linux-x86_64/bin:$PATH"
cargo build --release --target aarch64-linux-android
ls -lh target/aarch64-linux-android/release/cf-webui

#!/usr/bin/env bash
# Installs and launches the hello_world APK on an Android emulator, verifies the
# activity text, and shuts the emulator down on exit if this script started it.
#
# Usage: examples/android_app/run_on_emulator.sh [apk] [avd] [emulator] [adb] [system-image-paths]
#
# When `emulator`, `adb` and `system-image-paths` are given (the Bazel test does
# this with the hermetic SDK), a throwaway AVD is assembled from the hermetic
# system image. Otherwise the locally installed SDK/AVD is used.
set -euo pipefail

APK="${1:-${UNIFFI_APK:-bazel-bin/examples/android_app/hello_world_apk.apk}}"
AVD="${2:-${UNIFFI_AVD:-Pixel_8_API_35}}"
EMULATOR_BIN="${3:-${UNIFFI_EMULATOR:-}}"
ADB_BIN="${4:-${UNIFFI_ADB:-}}"
SYSTEM_IMAGE_PATHS="${5:-${UNIFFI_SYSTEM_IMAGE_PATHS:-}}"

PACKAGE="com.example.helloworld"
ACTIVITY="$PACKAGE/.MainActivity"
EXPECTED="2 + 3 = 5"
EMULATOR_PORT="5556"
AVD_NAME="uniffi_test"

# The system image ABI must match both the host and the APK.
ABI="${UNIFFI_ABI:-arm64-v8a}"
case "$ABI" in
    arm64-v8a) CPU_ARCH="arm64" ;;
    x86_64) CPU_ARCH="x86_64" ;;
    *)
        echo "unsupported ABI: $ABI" >&2
        exit 1
        ;;
esac

WORKDIR=""
STARTED_EMULATOR=0
EMULATOR_PID=""
cleanup() {
    if [ "$STARTED_EMULATOR" = "1" ]; then
        echo "Shutting down emulator..."
        "$ADB" emu kill >/dev/null 2>&1 || true
        if [ -n "$EMULATOR_PID" ]; then
            kill "$EMULATOR_PID" 2>/dev/null || true
        fi
    fi
    if [ -n "$WORKDIR" ]; then
        rm -rf "$WORKDIR"
    fi
}
trap cleanup EXIT

if [ ! -f "$APK" ]; then
    echo "APK not found: $APK (build it first, see BUILD)" >&2
    exit 1
fi

if [ -n "$EMULATOR_BIN" ]; then
    # Hermetic mode: assemble an AVD from the hermetic SDK.
    EMULATOR="$EMULATOR_BIN"
    ADB="$ADB_BIN"
    read -r -a image_files <<< "$SYSTEM_IMAGE_PATHS"
    SYSDIR=$(cd "$(dirname "${image_files[0]}")" && pwd)
    SDK_ROOT=$(cd "$SYSDIR/../../../.." && pwd)
    export ANDROID_HOME="$SDK_ROOT"
    export ANDROID_SDK_ROOT="$SDK_ROOT"

    WORKDIR=$(mktemp -d "${TMPDIR:-/tmp}/uniffi_emulator.XXXXXX")
    mkdir -p "$WORKDIR/avd/$AVD_NAME.avd" "$WORKDIR/emulator" "$WORKDIR/user"

    cat > "$WORKDIR/avd/$AVD_NAME.ini" <<EOF
avd.ini.encoding=UTF-8
path=$WORKDIR/avd/$AVD_NAME.avd
path.rel=avd/$AVD_NAME.avd
target=android-35
EOF

    cat > "$WORKDIR/avd/$AVD_NAME.avd/config.ini" <<EOF
AvdId=$AVD_NAME
PlayStore.enabled=false
abi.type=$ABI
avd.ini.displayname=$AVD_NAME
avd.ini.encoding=UTF-8
disk.dataPartition.size=2G
hw.accelerometer=yes
hw.audioInput=no
hw.audioOutput=no
hw.cpu.arch=$CPU_ARCH
hw.cpu.ncore=4
hw.gpu.enabled=yes
hw.gpu.mode=swiftshader_indirect
hw.keyboard=yes
hw.lcd.density=320
hw.lcd.height=1920
hw.lcd.width=1080
hw.ramSize=2048
image.sysdir.1=$SYSDIR/
tag.display=Default Android System Image
tag.id=default
vm.heapSize=256
EOF

    export ANDROID_AVD_HOME="$WORKDIR/avd"
    export ANDROID_EMULATOR_HOME="$WORKDIR/emulator"
    export ANDROID_USER_HOME="$WORKDIR/user"
    export ANDROID_SERIAL="emulator-$EMULATOR_PORT"
    EMULATOR_ARGS=(-avd "$AVD_NAME" -port "$EMULATOR_PORT")
else
    SDK="${ANDROID_HOME:-${ANDROID_SDK_ROOT:-$HOME/Library/Android/sdk}}"
    ADB="$SDK/platform-tools/adb"
    EMULATOR="$SDK/emulator/emulator"
    EMULATOR_ARGS=(-avd "$AVD")
fi

EMULATOR_LOG="${WORKDIR:-${TMPDIR:-/tmp}}/emulator.log"

if ! "$ADB" get-state >/dev/null 2>&1; then
    echo "Starting emulator..."
    nohup "$EMULATOR" "${EMULATOR_ARGS[@]}" \
        -no-snapshot -no-audio -no-window -no-boot-anim \
        -gpu swiftshader_indirect > "$EMULATOR_LOG" 2>&1 &
    EMULATOR_PID=$!
    STARTED_EMULATOR=1
fi

echo "Waiting for device..."
device_deadline=$((SECONDS + 120))
until "$ADB" get-state >/dev/null 2>&1; do
    if [ -n "$EMULATOR_PID" ] && ! kill -0 "$EMULATOR_PID" 2>/dev/null; then
        echo "Emulator exited before registering with adb; log:" >&2
        tail -30 "$EMULATOR_LOG" >&2
        exit 1
    fi
    if [ "$SECONDS" -ge "$device_deadline" ]; then
        echo "Emulator did not register with adb; log:" >&2
        tail -30 "$EMULATOR_LOG" >&2
        exit 1
    fi
    sleep 1
done

echo "Waiting for boot..."
boot_deadline=$((SECONDS + 300))
until [ "$("$ADB" shell getprop sys.boot_completed 2>/dev/null | tr -d '\r')" = "1" ]; do
    if [ "$SECONDS" -ge "$boot_deadline" ]; then
        echo "Emulator did not boot within 5 minutes; log:" >&2
        tail -30 "$EMULATOR_LOG" >&2
        exit 1
    fi
    sleep 2
done

echo "Installing $APK"
"$ADB" install -r "$APK"

# Old installs can leave the "built for an older version of Android" dialog on
# screen; it hides the activity from the UI dump.
dismiss_compat_dialog() {
    "$ADB" shell uiautomator dump /sdcard/window.xml >/dev/null 2>&1
    local xml
    xml=$("$ADB" shell cat /sdcard/window.xml 2>/dev/null)
    if ! echo "$xml" | grep -q 'built for an older version'; then
        return 0
    fi
    local bounds
    bounds=$(echo "$xml" |
        grep -o 'resource-id="android:id/button1"[^>]*bounds="\[[0-9]*,[0-9]*\]\[[0-9]*,[0-9]*\]"' |
        sed -E 's/.*bounds="\[([0-9]+),([0-9]+)\]\[([0-9]+),([0-9]+)\]".*/\1 \2 \3 \4/')
    if [ -n "$bounds" ]; then
        read -r x1 y1 x2 y2 <<< "$bounds"
        "$ADB" shell input tap $(((x1 + x2) / 2)) $(((y1 + y2) / 2))
        sleep 1
    fi
}

echo "Launching $ACTIVITY"
"$ADB" shell am start -n "$ACTIVITY" >/dev/null
sleep 3

dismiss_compat_dialog

"$ADB" shell uiautomator dump /sdcard/window.xml >/dev/null
if "$ADB" shell cat /sdcard/window.xml | grep -q "$EXPECTED"; then
    echo "OK: activity shows \"$EXPECTED\""
else
    echo "FAILED: expected \"$EXPECTED\"; UI dump follows:" >&2
    "$ADB" shell cat /sdcard/window.xml >&2
    echo "--- logcat ---" >&2
    "$ADB" logcat -d -s AndroidRuntime:E 2>/dev/null | tail -20 >&2
    exit 1
fi

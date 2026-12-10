#!/usr/bin/env bash
# Installs and launches the hello_world APK on an Android emulator, verifies the
# activity text, and shuts the emulator down on exit if this script started it.
#
# Usage: examples/android_app/run_on_emulator.sh [apk] [avd]
set -euo pipefail

APK="${1:-bazel-bin/examples/android_app/hello_world_apk.apk}"
AVD="${2:-${UNIFFI_AVD:-Pixel_8_API_35}}"

SDK="${ANDROID_HOME:-${ANDROID_SDK_ROOT:-$HOME/Library/Android/sdk}}"
ADB="$SDK/platform-tools/adb"
EMULATOR="$SDK/emulator/emulator"
PACKAGE="com.example.helloworld"
ACTIVITY="$PACKAGE/.MainActivity"
EXPECTED="2 + 3 = 5"

STARTED_EMULATOR=0
cleanup() {
    if [ "$STARTED_EMULATOR" = "1" ]; then
        echo "Shutting down emulator..."
        "$ADB" emu kill >/dev/null 2>&1 || true
    fi
}
trap cleanup EXIT

if [ ! -f "$APK" ]; then
    echo "APK not found: $APK (build it first, see BUILD)" >&2
    exit 1
fi

if ! "$ADB" get-state >/dev/null 2>&1; then
    echo "Starting emulator $AVD..."
    nohup "$EMULATOR" -avd "$AVD" -no-snapshot -no-audio -no-window >/dev/null 2>&1 &
    STARTED_EMULATOR=1
    "$ADB" wait-for-device
fi

echo "Waiting for boot..."
boot_deadline=$((SECONDS + 300))
until [ "$("$ADB" shell getprop sys.boot_completed 2>/dev/null | tr -d '\r')" = "1" ]; do
    if [ "$SECONDS" -ge "$boot_deadline" ]; then
        echo "Emulator did not boot within 5 minutes" >&2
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

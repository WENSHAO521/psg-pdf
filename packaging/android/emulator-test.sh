#!/usr/bin/env bash
# Install and use the Android package on an emulator (docs/android.md, "Testing").
#
#   packaging/android/emulator-test.sh <x86_64.apk> [api]     (default API level: 35)
#
# Starts an emulator of a small phone, opens a PDF the ways a user would, and fails if Panopage
# stops, logs an internal error, or a step doesn't reach its result. Screenshots and the system
# log go to emulator-out/, to look at what the checks can't judge.
set -euo pipefail
apk="${1:?usage: emulator-test.sh <x86_64.apk> [api]}"
api="${2:-35}"
: "${ANDROID_HOME:?set ANDROID_HOME to the Android SDK}"
out="$PWD/emulator-out"
app=com.panoramascholarly.psgpdf
image="system-images;android-$api;google_apis;x86_64"
mkdir -p "$out"
adb="$ANDROID_HOME/platform-tools/adb"
sdk="$ANDROID_HOME/cmdline-tools/latest/bin"

yes 2>/dev/null | "$sdk/sdkmanager" --install emulator platform-tools "$image" >/dev/null
echo no | "$sdk/avdmanager" create avd --force -n panopage -k "$image" -d pixel_5 >/dev/null
"$ANDROID_HOME/emulator/emulator" -avd panopage -no-window -no-audio -no-boot-anim -no-snapshot -gpu swiftshader_indirect -memory 4096 \
  >"$out/emulator.log" 2>&1 &
emulator=$!
finish() {
  "$adb" logcat -d >"$out/logcat.txt" 2>/dev/null || true
  kill "$emulator" 2>/dev/null || true
}
trap finish EXIT
timeout 300 "$adb" wait-for-device
timeout 300 "$adb" shell 'while [ "$(getprop sys.boot_completed)" != 1 ]; do sleep 1; done'
"$adb" root >/dev/null && "$adb" wait-for-device # to hand the app a document as another app would
"$adb" shell settings put global window_animation_scale 0
"$adb" logcat -c

step=0
shot() { # <name>: what the screen shows now
  step=$((step + 1))
  "$adb" exec-out screencap -p >"$out/$(printf %02d "$step")-$1.png"
}
fail() {
  shot failed
  echo "FAILED: $1" >&2
  exit 1
}
log() { "$adb" logcat -d -s RustStdoutStderr:* Panopage:* AndroidRuntime:E DEBUG:*; }
alive() {
  "$adb" shell pidof "$app" >/dev/null || { log | tail -n 60; fail "Panopage isn't running ($1)"; }
  if log | grep -q "internal error"; then log | tail -n 60; fail "internal error ($1)"; fi
}
wait_log() { # <text> <seconds> <what>
  for ((i = 0; i < $2; i++)); do
    if log | grep -qF -- "$1"; then return; fi
    sleep 1
  done
  log | tail -n 60
  fail "$3"
}
tap_text() { # <text>: taps a thing of Android's own screens by what it says
  local at
  "$adb" shell uiautomator dump /sdcard/ui.xml >/dev/null
  at="$("$adb" shell cat /sdcard/ui.xml | tr '>' '\n' | grep -F "\"$1\"" | head -n1 | sed -n 's/.*bounds="\[\([0-9]*\),\([0-9]*\)\]\[\([0-9]*\),\([0-9]*\)\]".*/\1 \2 \3 \4/p')"
  [[ -n "$at" ]] || return 1
  # shellcheck disable=SC2086 # four numbers
  set -- $at
  "$adb" shell input tap $((($1 + $3) / 2)) $((($2 + $4) / 2))
}

pdf="$out/sample.pdf"
python3 -I - "$pdf" <<'PY'
import sys
# Twelve pages of text, enough to scroll; a tolerant reader doesn't need the offsets' table.
pages, objects = 12, []
kids = " ".join(f"{4 + 2 * i} 0 R" for i in range(pages))
objects += ["<< /Type /Catalog /Pages 2 0 R >>", f"<< /Type /Pages /Count {pages} /Kids [{kids}] >>",
            "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>"]
for i in range(pages):
    lines = "".join(f"({'Page %d, line %d of the sample.' % (i + 1, n + 1)}) ' " for n in range(30))
    text = f"BT /F1 28 Tf 60 740 Td (Panopage {i + 1}) Tj /F1 12 Tf 20 TL {lines}ET"
    objects.append(f"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 595 842] /Resources << /Font << /F1 3 0 R >> >> /Contents {5 + 2 * i} 0 R >>")
    objects.append(f"<< /Length {len(text)} >>\nstream\n{text}\nendstream")
data, at = b"%PDF-1.7\n", []
for n, body in enumerate(objects, 1):
    at.append(len(data))
    data += f"{n} 0 obj\n{body}\nendobj\n".encode()
start = len(data)
data += f"xref\n0 {len(objects) + 1}\n0000000000 65535 f \n".encode() + b"".join(b"%010d 00000 n \n" % a for a in at)
data += f"trailer << /Size {len(objects) + 1} /Root 1 0 R >>\nstartxref\n{start}\n%%EOF\n".encode()
open(sys.argv[1], "wb").write(data)
PY

"$adb" install -r "$apk"
"$adb" push "$pdf" /sdcard/Download/sample.pdf >/dev/null

echo "== start"
"$adb" shell am start -W -n "$app/.MainActivity"
wait_log "renderer:" 60 "the interface didn't start"
sleep 6
shot home
alive start

echo "== a PDF from another app"
"$adb" shell am start -W -a android.intent.action.VIEW -t application/pdf --grant-read-uri-permission --grant-write-uri-permission \
  -d "content://com.android.externalstorage.documents/document/primary%3ADownload%2Fsample.pdf" "$app"
sleep 6
shot document
alive "opening a document"

echo "== scrolling"
"$adb" shell input swipe 540 1700 540 600 300
sleep 2
shot scrolled
"$adb" shell input swipe 540 1700 540 400 100
sleep 3
shot flung
alive scrolling

echo "== turning the phone, and back"
"$adb" shell settings put system accelerometer_rotation 0
"$adb" shell settings put system user_rotation 1
sleep 5
shot landscape
alive "in landscape"
"$adb" shell settings put system user_rotation 0
sleep 4

echo "== leaving and coming back"
"$adb" shell input keyevent KEYCODE_HOME
sleep 3
"$adb" shell am start -W -n "$app/.MainActivity"
sleep 4
shot returned
alive "coming back"

echo "== Back"
"$adb" shell input keyevent KEYCODE_BACK
sleep 2
shot back-to-home
alive Back
echo "all steps passed"

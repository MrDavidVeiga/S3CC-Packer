#!/usr/bin/env bash
# Stage 7/QA: runtime window smoke for a prebuilt Linux portable binary.
# Requires xvfb-run, dbus-run-session, xwininfo and scrot.
set -Eeuo pipefail
binary="${1:?Usage: qa-runtime-linux.sh <binary> <evidence-dir>}"
evidence="${2:?Evidence directory required}"
mkdir -p "$evidence"
binary="$(realpath "$binary")"
evidence="$(realpath "$evidence")"
test -s "$binary"
chmod +x "$binary"

if ldd "$binary" | tee "$evidence/ldd.txt" | grep -q 'not found'; then
  echo "Missing runtime shared libraries" >&2
  exit 1
fi

export QA_PACKER_BINARY="$binary" QA_EVIDENCE_DIR="$evidence"
xvfb-run -a -s '-screen 0 1440x900x24' dbus-run-session -- bash -euo pipefail -c '
  export GDK_BACKEND=x11
  export WEBKIT_DISABLE_COMPOSITING_MODE=1
  export NO_AT_BRIDGE=1
  "$QA_PACKER_BINARY" >"$QA_EVIDENCE_DIR/process.log" 2>&1 &
  pid=$!
  trap '\''kill "$pid" 2>/dev/null || true; wait "$pid" 2>/dev/null || true'\'' EXIT
  found=0
  for attempt in $(seq 1 55); do
    if ! kill -0 "$pid" 2>/dev/null; then
      echo "The app process exited before opening its window" >&2
      cat "$QA_EVIDENCE_DIR/process.log" >&2
      exit 1
    fi
    xwininfo -root -tree > "$QA_EVIDENCE_DIR/windows.txt" 2>&1 || true
    if grep -i "S3CC Packer" "$QA_EVIDENCE_DIR/windows.txt" >/dev/null; then
      found=1
      break
    fi
    sleep 1
  done
  if [[ "$found" != "1" ]]; then
    echo "The app did not map an identifiable S3CC Packer window" >&2
    cat "$QA_EVIDENCE_DIR/windows.txt" >&2 || true
    cat "$QA_EVIDENCE_DIR/process.log" >&2 || true
    exit 1
  fi
  sleep 3
  kill -0 "$pid"
  scrot "$QA_EVIDENCE_DIR/screenshot.png"
  test -s "$QA_EVIDENCE_DIR/screenshot.png"
  echo "PASS: app process alive and S3CC Packer X11 window mapped" | tee "$QA_EVIDENCE_DIR/result.txt"
'

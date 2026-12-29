#!/usr/bin/env bash
# Runs inside the container of check-package.sh: checks the files of the package, opens the app and waits for its window.
set -euo pipefail

program=federated-guild
identifier=org.opengrimoire.guild
title="Federated Guild"
seconds=60

desktop-file-validate "/usr/share/applications/$identifier.desktop"
test -x "/usr/bin/$program"
for size in 32 128 256; do
  test -f "/usr/share/icons/hicolor/${size}x${size}/apps/$program.png"
done
echo "ok: the files of the package"

HOME=$(mktemp -d)
XDG_RUNTIME_DIR=$(mktemp -d)
export HOME XDG_RUNTIME_DIR DISPLAY=:99
# The keyboard compiler of the screen writes many warnings that say nothing about the app.
Xvfb "$DISPLAY" -screen 0 1280x800x24 -nolisten tcp 2>/dev/null &
for _ in $(seq "$seconds"); do
  xwininfo -root >/dev/null 2>&1 && break
  sleep 1
done

"$program" 2>"$HOME/errors.txt" &
app=$!
seen=
for _ in $(seq "$seconds"); do
  if ! kill -0 "$app" 2>/dev/null; then
    cat "$HOME/errors.txt"
    echo "The app ended before its window opened." >&2
    exit 1
  fi
  if xwininfo -root -tree | grep --quiet --fixed-strings "\"$title\""; then
    seen=yes
    break
  fi
  sleep 1
done
if [ -z "$seen" ]; then
  cat "$HOME/errors.txt"
  echo "No window in $seconds seconds." >&2
  exit 1
fi
echo "ok: the window opens"

# The system joins the window to the entry of the menu by this name.
xprop -name "$title" WM_CLASS | grep --fixed-strings "$identifier"
echo "ok: the window has the identifier of the entry"

sleep 5
kill -0 "$app"
echo "ok: the app stays open"
test -d "$HOME/.local/share/$identifier"
echo "ok: the data is in the folder of the person"
kill "$app"

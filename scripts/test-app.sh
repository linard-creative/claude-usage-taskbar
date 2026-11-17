#!/bin/bash
# Build the release app as "Claude Usage.app" and start it in the menu bar. "test-app.sh stop" quits it.
set -e
if [ "$1" = "stop" ]; then
  pkill -f '/claude-usage-tray$' || true
  echo "Stopped."
  exit 0
fi
cd "$(dirname "$0")/.."
# A running copy would keep the old binary in use.
pkill -f '/claude-usage-tray$' || true
scripts/build.sh
open "target/release/Claude Usage.app"
echo
echo "Started. Look for the icon in the menu bar, top right."
echo "What to check: docs/milestone.md, section M5."
echo "To stop: click the icon's menu, Quit - or run: scripts/test-app.sh stop"

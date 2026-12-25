#!/bin/sh
set -eu

# Use the installed application and its default 1180 × 704 window at 1:1 scale.
export WINIT_X11_SCALE_FACTOR=1 LIBGL_ALWAYS_SOFTWARE=1
mkdir -p target/smart-test
unshuffle-rows &
pid=$!
trap 'kill "$pid" 2>/dev/null || true' EXIT
window=$(timeout 30 xdotool search --sync --onlyvisible --name '^Unshuffle Rows$' | head -n 1)
xdotool windowfocus "$window"
sleep 1

click() {
    xdotool mousemove --window "$window" "$1" "$2" sleep 0.15 click 1
    sleep 0.6
}
capture() {
    import -silent -window "$window" "target/smart-test/$1.png"
}

click 1106 34  # English
click 768 34   # Smart Recovery
click 1046 305 # Try example
capture setup
click 1027 614 # Analyze file
capture proposal
click 1034 120 # Preview correction
capture preview
click 1026 490 # Approve the first exchange
click 868 490  # Skip the second exchange
capture decisions

# Verify the visible result rather than just the presence of an X11 window.
tesseract target/smart-test/decisions.png stdout --psm 11 > target/smart-test/decisions.txt
grep -i '2 approved cells' target/smart-test/decisions.txt

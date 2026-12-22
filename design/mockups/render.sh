#!/bin/sh
# Render mockup pages to PNG. Usage: ./render.sh [name ...]   (no args = all)
cd "$(dirname "$0")"
[ $# -eq 0 ] && set -- $(ls [abcdef][0-9][0-9]-*.html | sed 's/\.html$//')
for n in "$@"; do
  google-chrome --headless=new --disable-gpu --hide-scrollbars --force-device-scale-factor=1 \
    --window-size=1920,1080 --virtual-time-budget=1500 \
    --screenshot="screenshots/$n.png" "file://$PWD/$n.html" >/dev/null 2>&1 && echo "$n.png"
done

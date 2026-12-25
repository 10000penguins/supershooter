#!/bin/bash
# Launcher for Anbernic's stock firmware, which lists every *.sh in Roms/APPS.
# The game itself is in the "supershooter" folder next to this file.

cd "$(dirname "$0")/supershooter" || exit 1
exec > log.txt 2>&1 # the stock menu discards output
chmod +x supershooter 2>/dev/null
./supershooter
echo "exit code: $?"

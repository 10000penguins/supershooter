#!/bin/bash
# Launcher for Anbernic's stock firmware, which lists every *.sh in Roms/APPS.
# The game itself is in the "supershooter" folder next to this file.

cd "$(dirname "$0")/supershooter" || exit 1
exec > log.txt 2>&1 # the stock menu discards output
chmod +x supershooter 2>/dev/null

# The stock firmware's own helper for the volume buttons. The menu's volume
# control does not run during a game, so every app has to start this.
for helper in /mnt/mod/ctrl/volumeCtrl.dge /usr/bin/volumeCtrl.dge; do
  if [ -x "$helper" ]; then
    LD_LIBRARY_PATH=/usr/lib32:/usr/lib:/mnt/vendor/lib "$helper" &
    trap "kill $! 2>/dev/null" EXIT
    break
  fi
done

./supershooter
echo "exit code: $?"

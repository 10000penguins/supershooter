#!/bin/bash
# Builds, then copies the game to the Roms/APPS folder of the SD card.
#   scripts/deploy.sh /mnt/e/Roms/APPS                    (card in this computer)
#   scripts/deploy.sh root@192.168.1.50:/mnt/mmc/Roms/APPS (SSH, if you set it up)
set -euo pipefail
[ $# -eq 1 ] || { sed -n '2,4s/^# *//p' "$0" >&2; exit 1; }
dest="$1"
case "$dest" in
  *:*) ;;
  *) [ -d "$dest" ] || { echo "No such folder: $dest (is the SD card mounted?)" >&2; exit 1; }
     dest="$(realpath "$dest")" ;;
esac
cd "$(dirname "$0")/.."
scripts/build.sh
scp -r dist/Supershooter.sh dist/supershooter "$dest/"
sync
echo "Copied to $dest"

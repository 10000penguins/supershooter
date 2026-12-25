#!/bin/bash
# Builds, then copies the game to the handheld's Roms/APPS folder.
#   scripts/deploy.sh                      (over SSH, to the address below)
#   scripts/deploy.sh /mnt/e/Roms/APPS     (SD card in this computer)
#   scripts/deploy.sh user@host:/path/APPS (another address)
set -euo pipefail
DEFAULT_DEST="root@192.168.0.169:/mnt/mmc/Roms/APPS"
[ $# -le 1 ] || { sed -n '2,5s/^# *//p' "$0" >&2; exit 1; }
dest="${1:-$DEFAULT_DEST}"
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

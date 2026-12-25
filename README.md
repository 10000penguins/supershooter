# Supershooter

A small bullet hell starter for the Anbernic RG40XX H on its **stock firmware**.
The ship fires by itself: dodge, and stay under the boss to damage it.

| Handheld | Keyboard | Action |
|---|---|---|
| D-pad / stick | Arrows | Move |
| A, B, L1 or R1 | Left Shift | Move slowly (the white dot is your hitbox) |
| Start | Enter | Pause / restart after game over |
| Menu, or Start+Select | Escape | Quit |

## Put it on the handheld

    scripts/build.sh    # fills dist/; needs only rustup

Copy **both** items in `dist/` into `Roms/APPS` on the SD card, then start
"Supershooter" from the handheld's APPS menu. `scripts/deploy.sh`
builds and copies over SSH to the address set at the top of that script;
`scripts/deploy.sh <APPS folder>` copies to an SD card instead. In WSL, mount the card first (here as drive E):

    sudo mkdir -p /mnt/e && sudo mount -t drvfs E: /mnt/e

If it does not start, look at `Roms/APPS/supershooter/log.txt` on the card.

## Run on the PC

    cargo run
    cargo test

## Code

- `src/game.rs` - rules only. New bullet patterns go in `fire_pattern`.
- `src/canvas.rs` - software drawing. `src/main.rs` - 60 Hz loop and scene.
- `src/handheld.rs` - `/dev/fb0` screen and `/dev/input/js*` controls.
- `src/desktop.rs` - PC test window.
- `device/Supershooter.sh` - launcher that the stock menu runs.

# Supershooter

A ragdoll shooter for the Anbernic RG40XX H on its **stock firmware**.
You are a loose-jointed stick figure who fires from both arms without stopping.
Shots go wherever your arms point, and they wave about by themselves; brace to aim
straight up. Sudden moves send you somersaulting, and the ground can trip you,
prop you up or, if you come down gently or braced, let you stand. Alien ships come in 15 waves, each kind with its own weapon and a
mothership every fifth wave. Then the waves repeat, tougher.

| Handheld | Keyboard | Action |
|---|---|---|
| D-pad / stick | Arrows | Move |
| A, B, L1 or R1 | Left Shift | Brace: stiff arms, slower movement |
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
    cargo run -- --sounds   # hear every effect
    cargo run -- --music music.wav   # save the soundtrack
    cargo run -- --screenshot out.ppm 8 500   # wave 8 after 500 frames

Sound needs `aplay`, which the handheld has. On Ubuntu or WSL:
`sudo apt install alsa-utils libasound2-plugins`.

## Code

- `src/aliens.rs` - ships, weapons, and the `WAVES` list to edit.
- `src/ragdoll.rs` - the hero's physics.
- `src/game.rs` - rules: hits, health, score, waves.
- `src/audio.rs` - sound effects, made in code; edit the `notes` table.
- `src/music.rs` - the soundtrack, an original techno loop; edit its note tables.
- `src/scene.rs` - what everything looks like. `src/canvas.rs` - drawing tools.
- `src/main.rs` - 60 Hz loop.
- `src/handheld.rs` - `/dev/fb0` screen and `/dev/input/js*` controls.
- `src/desktop.rs` - PC test window.
- `device/Supershooter.sh` - launcher that the stock menu runs.

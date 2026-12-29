# Supershooter

A ragdoll shooter for the Anbernic RG40XX H on its **stock firmware**.
You are a loose-jointed stick figure who fires from both arms without stopping.
Shots go wherever your arms point. Aim them with the right stick; left alone they
wave about above you. Brace to hold them steady. Sudden moves send you somersaulting, and the ground can trip you,
prop you up or, if you come down gently or braced, let you stand.

Beat 30 waves to win. There are 12 kinds of alien ship, each with its own weapon,
and every fifth wave brings a boss with smaller weapons as modules and big
lasers: one on the first boss, one more on each after it. A shield protects the boss from most damage until
you have shot them all off; then its lasers fire twice as often. Kills earn points, getting hit costs
some, and every player's ten best scores are kept.

| Handheld | Keyboard | Action |
|---|---|---|
| Left stick / D-pad | W A S D | Move |
| Right stick | Arrows | Aim |
| A, B, L1 or R1 | Left Shift | Brace: stiff arms, slower movement |
| Start | Enter | Pause / continue |
| A | Space | Choose in menus |
| B | Backspace | Back in menus; give up while paused |
| Menu, or Start+Select | Escape | Quit |
| Volume buttons | | Volume, through the firmware's own helper |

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

## High scores and versions

Scores are kept in `scores.txt` next to the program (on the card:
`Roms/APPS/supershooter/scores.txt`), and deploying leaves them alone. Each
major.minor version in `Cargo.toml` has its own lists; left and right page through
the versions, up and down through everyone's scores and each player's own ten best. **After changing the balance, raise the minor version**, so that new scores
only compete with scores from the same rules.

## Code

- `src/aliens.rs` - ships, bosses and their modules, weapons, and the `WAVES` list to edit.
- `src/ragdoll.rs` - the hero's physics.
- `src/game.rs` - rules: hits, health, score, waves.
- `src/audio.rs` - sound effects, made in code; edit the `notes` table.
- `src/music.rs` - the soundtrack, an original techno loop; edit its note tables.
- `src/scene.rs` - what everything looks like. `src/canvas.rs` - drawing tools.
- `src/app.rs` - title, name entry and high score screens. `src/scores.rs` - the score file.
- `src/main.rs` - 60 Hz loop.
- `src/handheld.rs` - `/dev/fb0` screen and `/dev/input/js*` controls.
- `src/desktop.rs` - PC test window.
- `device/Supershooter.sh` - launcher that the stock menu runs.

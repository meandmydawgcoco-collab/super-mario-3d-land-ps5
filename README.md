# Super Mario 3D Land for PS5

> [!WARNING]
> **NEVER run random, untrusted PowerShell scripts from strangers.** Not from issues, comments, Discord or videos.
> A command like `iex (irm ...)` downloads and runs a program from someone else's site, and can take over your PC.
> This project never asks you to paste one: the only PowerShell it uses is in its own files and releases.
> If a comment tells you to run one, don't, and report it.

Super Mario 3D Land (3DS) on a jailbroken PS5, at up to 4K, with widescreen 3D and a layout that follows the game.
Its code is recompiled with 3dsrecomp, it runs on [Zakuro](https://github.com/fearkov/zakuro) (the PS5 core is a patch
to Zakuro 0.2.33) and it draws with [PS5_Vulkan](https://github.com/mihawk-99/PS5_Vulkan) (Mesa RADV).

## Bring your own game

**No game files are in this repository or its releases, and none ever will be.**
You need your own decrypted dump of the European 3DS game (title `0004000000053F00`).

The PS5 app has the game's own code built into it, made from your dump on your PC. That app is yours alone: never
share your `eboot.bin`. So this release is the source and the scripts to build it, not a ready-made app.

## What it does

- **Up to 4K**: 1x to 9x the 3DS's resolution. 6x (1440p) is the default, 5x suits a 1080p TV, 9x is true 4K.
- **16:9 or 21:9**: the 3D is drawn wider, not stretched. Or keep the 3DS's own shape.
- **The screens follow the game**: levels fill the TV, with the spare item small in the corner while you have one. The
  world map's lower screen shows small beside the map, and menus show both screens. Or pick a fixed layout.
- **A menu on the touchpad click**: cheats (game speed, infinite lives, stop the clock), display, controls, save states and the app's settings (resolution, picture
  filter, volume, language, button layout and more).

## Status

A first version, tested on one PS5 (jailbroken, homebrew installed to `/data/homebrew/PPSA93190`):

- World 1-1 and 12 more levels from worlds 1 to 8 (cave, desert, underwater, ghost house, airship, Bowser's castles) ran
  for about a minute and a half each at 4K, at about 60 frames a second, without a crash.
- **Not tested yet:** boss fights, the later parts of levels, whole play sessions of an hour or more, the right stick's
  camera and "always run" on a real controller.
- **One open bug:** after changing the screen shape on the world map, the picture was once seen switching between wide
  and the 3DS's shape during jumps. It hasn't been reproduced. If you see it, please open an issue.

## Controls

| PS5 | 3DS | In the game |
| --- | --- | --- |
| Cross | A | Jump, confirm |
| Circle | B | Jump, back (the menu can swap Cross and Circle to match the 3DS) |
| Square / Triangle | Y / X | Run and use the power-up |
| L1 / R1 | L / R | Crouch |
| Left stick | Circle Pad | Move |
| Options | START | Pause |
| Touchpad | Touch screen | Touch the bottom screen |
| L2 / R2 | | Use the spare item |
| Right stick | | Turn the camera |
| Right stick click | | Both screens side by side, and back |
| Touchpad click | | The app's menu |
| Options + Touchpad click | | Quit to the PS5 home screen |

## Building the app

You need a Windows PC with WSL (Ubuntu), about 30 GB free and a couple of hours the first time.

1. **Tools on Windows**: Rust (`rustup target add x86_64-unknown-freebsd`, `rustup component add rust-src`),
   Visual Studio 2022 Build Tools with its clang (or the LLVM release from llvm.org), Git for Windows, and the
   [ps5-payload-sdk](https://github.com/ps5-payload-dev/sdk) v0.50 unpacked in `sdk-bin/`.
2. **Zakuro with the PS5 changes**: get Zakuro's source at version 0.2.33 (https://github.com/fearkov/zakuro)
   into `zakuro-3dl/`, then `git apply zakuro-patch/super-mario-3d-land-ps5.patch` inside it.
3. **The PS5 core**: in Git Bash, `bash ps5/build-core.sh zakuro-3dl target-3dl-std`.
4. **WSL, once**: `sudo bash ps5/wsl/01-packages.sh`, then `bash ps5/wsl/02-build.sh`
   (fetches and builds PS5_Vulkan's RADV).
5. **Your game's code**: build the patched Zakuro for Windows (`cargo build --release -p zakuro` in
   `zakuro-3dl/`) and run `zakuro.exe --port-code "<your game>.cia" - ps5/out/game-code-3dl`.
   It takes a few seconds and writes the game's code as C.
   Then in WSL `bash ps5/wsl/04-game-code.sh 3dl` (on a PC with little memory, put
   `JOBS=4` in front of it).
6. **The app**: in WSL `bash ps5/wsl/03-link.sh 3dl`. It makes `ps5/out/app-PPSA93190/`
   (`eboot.bin`, `sce_sys`, `sce_module`).
7. **On the PS5**: copy that folder to `/data/homebrew/PPSA93190/`, put your game there as
   `game.cia` (or `.3ds`), and register the app with your homebrew loader.

Saves, settings and logs are kept in `/data/homebrew/PPSA93190/`.

## Licenses

- This repository's own files: MIT (`LICENSE`).
- Zakuro: MIT (`zakuro-patch/LICENSE-zakuro.txt`).
- PS5_Vulkan, its Mesa fork and payload SDK fork are fetched by `02-build.sh` under their own licenses
  (GPL-3.0-or-later / MIT). None of their files are in this repository. An app you build links
  PS5_Vulkan's RADV (GPL-3.0-or-later): if you ever share a built app, offer its source under GPL-3.
  But never share an app with your game's code in it.

Super Mario is Nintendo's. This project is not made or endorsed by Nintendo.

## Request a feature

Is there something you'd like to see? [Open an issue](https://github.com/meandmydawgcoco-collab/super-mario-3d-land-ps5/issues/new)
and describe it. Feature requests are shared across all of these game ports, and we'll try to add them to
every game, not just this one.

# Super Mario 3D Land for PS5

> [!WARNING]
> **NEVER run random, untrusted PowerShell scripts from strangers.** Not from issues, comments, Discord or videos.
> A command like `iex (irm ...)` downloads and runs a program from someone else's site, and can take over your PC.
> This project never asks you to paste one: the only PowerShell it uses is in its own files and releases.
> If a comment tells you to run one, don't, and report it.

Super Mario 3D Land (3DS) on a jailbroken PS5, at up to 4K, with widescreen 3D and a layout that follows the game.
Its code is recompiled with 3dsrecomp, it runs on [Zakuro](https://github.com/fearkov/zakuro) (version 0.2.33, changed for the PS5) and it draws with [PS5_Vulkan](https://github.com/mihawk-99/PS5_Vulkan) (Mesa RADV).

## How to play

**No game files are in this repository or its releases, and none ever will be.**
You need a jailbroken PS5, a Windows PC, and your own decrypted dump of the European 3DS game (title `0004000000053F00`).

1. Download **Super-Mario-3D-Land-PS5.zip** and **Make-PS5-game-file.zip** from the
   [latest release](https://github.com/meandmydawgcoco-collab/super-mario-3d-land-ps5/releases/latest).
2. **On your PC**, unzip the second one and double-click `Make-PS5-game-file.exe`. Pick your game. It makes
   `0004000000053F00.ps5.prx`, the game's code turned into PS5 code. This took 5 to 6 minutes on a 6-core laptop processor (Ryzen 5 7535HS); older PCs take longer. It keeps the PC busy.
   The first time it downloads a C compiler (Zig, about 100 MB, from ziglang.org or its mirrors).
3. **On your PS5**, put the app's folder `PPSA93190` in `/data/homebrew/`, and copy these next to its `eboot.bin`:
   - your game, as `game.cia` (or `.3ds`)
   - `0004000000053F00.ps5.prx`
4. Register the app with your homebrew loader and start it.

If a file is missing or didn't copy fully, the app says so in a PS5 notification and stops.

**Never share your `.ps5.prx`**: it's the game's own code, for your PS5 only. The app itself has no game code in it.

## What it does

- **Up to 4K**: 1x to 9x the 3DS's resolution. 6x (1440p) is the default, 5x suits a 1080p TV, 9x is true 4K.
- **16:9 or 21:9**: the 3D is drawn wider, not stretched. Or keep the 3DS's own shape.
- **The screens follow the game**: levels fill the TV, with the spare item small in the corner while you have one. The
  world map's lower screen shows small beside the map, and menus show both screens. Or pick a fixed layout.
- **A menu on the touchpad click**: cheats (game speed, infinite lives, infinite health, stop the clock), display, controls, save states and the app's settings (resolution, picture
  filter, volume, language, button layout and more).
- **Super Mario Odyssey moves (beta)**: see below. Mario's moves are off until you turn them on.
- **Teleport, Leftovers, Debug and For nerds** in the same menu: go to any level or spot, visit a room with 18 things that sit in
  the game's files but in almost none of its levels (made from your own copy), get unstuck, and read what odd things Nintendo left in the game.
- **Swap L1/R1 and L2/R2** if you'd rather crouch with the triggers.

## Odyssey moves (beta)

> **Beta:** only this Odyssey part is in beta. It's new, so expect a rough edge here and there. With it off, the game plays exactly as it is.

Click the touchpad and go to the **Odyssey (beta)** tab. You can change these any time, also in a level.
The extras are in lists that open and close, from moves and moons to whole new worlds. Each one has its own switch.

| Option | What it does |
| --- | --- |
| **Mario moves like in Odyssey** | **Off**, **Simple** (animations made for this port, no other files needed) or **Real Odyssey** (Mario's real animations and the real Cappy, from your own copy of Super Mario Odyssey) |
| **Camera** | The game's own, Free, or Behind Mario: the right stick turns it |
| **Camera with bosses** | The same as everywhere, from above, or the game's own: for Boom Boom, Pom Pom and Bowser |
| **Power Moons** | With **Real Odyssey**. Seven to nine in every level, 731 in all, shaped like the ones in your files and each with its own title. Mario or Cappy takes them. Works from the next start of the game |
| **Buried moons** | From World 2 on, most levels have a moon under the ground. A signal gets quicker the nearer Mario is, and he looks around for it. Ground pound on the spot |
| **Moon rumors** | With **Real Odyssey**. In the new worlds somebody always knows about a moon you haven't found yet |
| **Moons open the gates** | Levels locked behind Star Medals also open with that many Power Moons. The world map shows how many each one needs |
| **Odyssey health** | With **Real Odyssey**. Three hits like in Odyssey, no small Mario and no power-ups. A coin gives one back, a power-up all three. 50 levels hide a Life-Up Heart, and with it there are six. The star still makes Mario invincible |
| **Bubble rescue** | A fall into a pit costs one heart (or the power-up), and a bubble carries Mario back to safe ground. Lava is still lava |
| **Through Mario's eyes** | Click the left stick to look around the way Mario sees it, click again to go back |
| **Hints** | While you look through Mario's eyes, the Star Medals and Power Moons you still need light up with how far away they are. Buried moons stay a secret |
| **Mini map** | The level around Mario from above: its ground, coins, Star Medals, moons, enemies, pipes and flags |
| **No timer** | No clock in the corner and no time running out |
| **Speedrun timer** | Times every level to the flagpole and keeps your best time |
| **Ghost of the best run** | Your fastest run through a level comes along as a ghost, from the second time on |
| **Snapshot mode** | Down on the D-pad stops the game, and you take your picture from anywhere |
| **Action guide** | Pause in a level and press Square: every move and how it's done |
| **Daredevil** | One hit and it's over |
| **Moon gravity** | Mario jumps and falls like in the Moon Kingdom |
| **Night** | The sun is down in every level |
| **Super speed** | With the Odyssey moves on. Mario runs almost twice as fast |
| **No autoscrolling** | Levels that move on by themselves wait for Mario |
| **Mirror mode** | Every level the other way round, left is right |
| **Coins instead of lives** | Coins add up from level to level, up to 9999. Losing a try costs 10 of them and no life |
| **Enemies** | **Regular** · **Extra** · **High** · **Extreme**: more enemies in every level, of the kinds that belong there. From the next start of the game |
| **New bosses** | With **Real Odyssey**. Knucklotec and Madame Broode board the airships of Worlds 2, 3, 4 and 6, in fights made for Cappy. From the next start of the game |
| **Power lines** | With **Real Odyssey**. Live wires in 15 levels: throw Cappy at the light on a pole and zip along as a spark. From the next start of the game |
| **Zippers** | With **Real Odyssey**. Zipped-up cloths in 6 levels: throw Cappy at the tab and pull it open. From the next start of the game |
| **Old-school walls** | With **Real Odyssey**. 9 levels hide a wall of dots to run and jump through like it's 1985. From the next start of the game |
| **The Claude world** | With **Real Odyssey**. A new world with a page of its own: press Triangle on the world map. Eight levels, each with its own idea: the Sundial Oasis, the Lantern Marsh, the Clockwork Orchard, the Upside Reef, Kiln Town, the Glass Glacier, Origami Heights and The Drawing Board with its own boss. A Toad House there sells outfits for coins, all 51 of Odyssey's among them, each with its own hat to throw. Your save file isn't touched |
| **Odyssey's music in the Claude world** | With **Real Odyssey**. The levels play music from your own Odyssey files instead of their own songs |
| **Odyssey's kingdoms** | With **Real Odyssey**. World 2 on the same page: Odyssey's own places as levels, built on your machine from your own files. First stop, the Cap Kingdom, with its hat people, frogs and a boss on the tower. From the next start of the game |
| **Riddle keeper** | With **Real Odyssey**. Somebody large sits on the Cap Kingdom's bridge. Three right answers and he lets you by |
| **Without a hat** | With **Real Odyssey**. Throw Cappy at the hat stand on the bridge: he takes a break, and twenty seconds of hat ships come up out of the mist |
| **The painting** | With **Real Odyssey**. A painting on the Cap Kingdom's plaza that Mario can walk into |
| **Cappy** | Off keeps the cap on Mario's head, all the other moves stay |
| **Homing throw** | A second throw sends Cappy after the nearest enemy. Off by default, so he flies where you aim |
| **Captures** | With **Real Odyssey**. Throw Cappy at a Goomba, Paragoomba, Bullet Bill, Banzai Bill, Cheep Cheep, Hammer Bro, Boomerang Bro, Chain Chomp, Lava Bubble, Koopa Troopa, Dry Bones, Spiny, Bob-omb, Thwomp, Pokey, Boo or Blooper and Mario takes it over: Goombas stack, Paragoombas and bills fly, Cheep Cheeps swim, the Bros throw (throw button), the Chain Chomp dashes on its chain (throw button), the Lava Bubble swims through lava and leaps out of it (jump). Crouch lets go |
| **Quicker pipes** | Roll or ground pound into a pipe to go straight in |
| **Quicker cannons** | Ground pound into a cannon to go straight in. On from the start |
| **Quick buttons** | What Mario does shows up about a twentieth of a second sooner after a press. On from the start |
| **Odyssey sounds** | Mario's moves, Cappy, pipes and water sound like in Odyssey. Needs `SoundData` in your files |
| **Cappy with every power-up** | With a power-up on, Triangle throws Cappy and Square stays the power-up's own |
| **Cappy collects** | On, he brings back the coins, Star Medals and items he flies through |

With **Real Odyssey** Mario also takes hits like in Odyssey (thrown back, without the game stopping), and dozes off when you leave him alone.

**Real Odyssey** needs `ObjectData` (and `SoundData` for the sounds) from your own dump of Super Mario Odyssey, in
`/data/homebrew/PPSA93190/zakuro-data/odyssey/`. From `ObjectData` it reads `Mario.szs`, `MarioCap.szs`,
`MarioHeadTexture.szs`, `CapManHeroEyes.szs`, `PlayerAnimation.szs`, `PlayerAnimationHandL.szs`, `PlayerAnimationHandR.szs`, `Shine.szs` (moons), `LifeMaxUpItem.szs` (Life-Up Hearts),
`MarioColorLuigiCap.szs` and `MarioColorLuigiHeadTexture.szs` (Luigi's Cappy). The simplest way is to copy both folders whole.
For less space, these are the files the other options read:

| Option | From `ObjectData` | From `SoundData` |
| --- | --- | --- |
| New bosses | `BossKnuckleBody`, `BossKnuckleL`, `Breeda`, `BreedaWanwan`, `BreedaChain`, `EnemyCapBreedaWanwan` | `BossKnuckle.aras`, `BossBreeda.aras` |
| Power lines | `ElectricWireMover`, `ElectricWireTargetEnd` | |
| Zippers | `Fastener`, `FastenerBaseLake`, `FastenerExGround000` | |
| Old-school walls | `Mario2D`, `MarioColorLuigi2D`, `Kuribo2D`, `NokonokoGreen2D`, `BlockBrick2D`, `BlockQuestion2D`, `BlockEmpty2D`, `CoinDot`, `Dokan2D`, `DokanChange2D`, `LifeUpItem2D`, `Theater2DExGround000` | `stream/RsBgmM1PL...`, `stream/RsBgmM1UG...` |
| Odyssey's music in the Claude world | | in `stream`: `StmRsBgmDesertMain`, `StmRsBgmDesertNight`, `StmRsBgmForest`, `StmRsBgmSea01`, `StmRsBgmLava`, `RsBgmSnow...`, `StmRsBgmSky01`, `RsBgmExAthletic.k...`, `RsBgmBossMofumofu...`, `RsBgmShop01.k...` |
| Odyssey's kingdoms | all that start with `CapWorldHome`, the two of the power lines, `CapMan`, `Frog`, `Stacker`, `StackerCap`, `SphinxQuiz` | `stream/RsBgmHat...`, `NpcVoiceCap.aras` |
| Odyssey's outfits in the Toad House | all that start with `Mario` | |

None of its files are in this repository or its releases.

The Claude world's own songs come with the app, in `zakuro-data/claude-music`. They were made with Suno AI.

Not included: two-player Cappy. Controller vibration is there as a test and off by default. It isn't proven safe yet: an older test build with vibration, light bar and trigger effects once made a whole PS5 crash. Leave it off unless you want to help test, and save first.

## Status

Tested on one PS5 (jailbroken, homebrew installed to `/data/homebrew/PPSA93190`):

- World 1-1 and 12 more levels from worlds 1 to 8 (cave, desert, underwater, ghost house, airship, Bowser's castles) ran
  for about a minute and a half each at 4K, at about 60 frames a second, without a crash.
- With the Odyssey moves and the camera behind Mario: seven levels at 1440p and three of them at 4K, about a minute each,
  also at about 60 frames a second without a crash.
- **Not tested yet:** the later parts of most levels, whole play sessions of an hour or more, and "always run" and the
  swapped shoulder buttons on a real controller.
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

## Building it yourself

All the source is here as normal files: `zakuro/` is Zakuro 0.2.33 with the PS5 changes, `ps5/` is the PS5 app and
`ps5/maker/` the PC tool. You need a Windows PC with WSL (Ubuntu), about 30 GB free and a couple of hours the first time.

1. **Tools on Windows**: Rust (`rustup target add x86_64-unknown-freebsd`, `rustup component add rust-src`),
   Visual Studio 2022 Build Tools with its clang (or the LLVM release from llvm.org), Git for Windows, and the
   [ps5-payload-sdk](https://github.com/ps5-payload-dev/sdk) v0.50 unpacked in `sdk-bin/`.
2. **The PS5 core**: in Git Bash, `bash ps5/build-core.sh "$PWD/zakuro" "$PWD/target-3dl-std"`.
3. **WSL, once**: `sudo bash ps5/wsl/01-packages.sh`, then `bash ps5/wsl/02-build.sh`
   (fetches and builds PS5_Vulkan's RADV).
4. **The app**: in WSL `NO_GAME_CODE=1 bash ps5/wsl/03-link.sh 3dl`. It makes `ps5/out/app-PPSA93190/`
   (`eboot.bin`, `sce_sys`, `sce_module`).
5. **The PC tool**: in Git Bash with MinGW's gcc, `bash ps5/maker/build.sh`.

Saves, settings and logs are kept in `/data/homebrew/PPSA93190/`.

## Licenses

- **The app and the PC tool you download are GPL-3.0-or-later** (`LICENSE-GPL-3.0.txt`), because they contain parts of
  [PS5_Vulkan](https://github.com/mihawk-99/PS5_Vulkan) (commit `7f492b4c6f67a4e8c8c67a4272cfeef22abea9cc`: its RADV
  driver, its small `libc.prx` and `ps5-native-tool`). This repository, that commit and what its scripts fetch are the full source.
- This repository's own files: also MIT (`LICENSE`). Zakuro and 3dsrecomp: MIT (`zakuro/LICENSE`).
- `ps5/maker/native/`: ps5-native-tool, GPL-3.0-or-later. `ps5/maker/zlib/`: zlib's own license.

Super Mario is Nintendo's. This project is not made or endorsed by Nintendo.

## Request a feature

Is there something you'd like to see? [Open an issue](https://github.com/meandmydawgcoco-collab/super-mario-3d-land-ps5/issues/new)
and describe it. Feature requests are shared across all of these game ports, and we'll try to add them to
every game, not just this one.

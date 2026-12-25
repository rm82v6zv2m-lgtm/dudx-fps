# DUDX FPS

**DUDX FPS makes Wizard101 run smoothly.** It is a single file that you put into the game's folder.

![A crowd of players around the pond in the Commons](images/crowd.jpg)

## What you get

![Frames per second in a crowd. Normal Game: 55 on average. DUDX FPS: 190 on average](images/fps.svg)

- **More than three times the frames**.
- **Fewer stutters.** Even its slowest moments are faster than the game alone is on average.
- **The same picture.** No AI-Frames or Frame-Generation is used.

Measured on an **Intel i9-14900K** and a **GeForce RTX 5090**, with ~100 characters.

## Why the game is slow & how we fix it

Wizard101 does almost everything on a single core, while other cores and the GPU waits.

![The normal game creates one frame in the same amount of time, during which DUDX FPS makes more than three](images/cores.svg)

- **Multithreading.** DUDX FPS introduces multithreading, making better use of multiple cores.
- **Filling the gaps.** When the game is late, DUDX FPS renders an extra picture in which everything has moved on a little. This is not frame-generation. DUDX FPS is aware of the game-world and can simply render a half-updated world.

## Install it

1. Close the game.
2. Download [`d3d9.dll`](https://github.com/rm82v6zv2m-lgtm/dudx-fps/releases/latest/download/d3d9.dll) and put it into the game's `Bin` folder, usually `C:\ProgramData\KingsIsle Entertainment\Wizard101\Bin`.
3. Start the game as always.

To remove it, close the game and delete that file.

## While you play

![The overlay in its three sizes, and the letters DUDX FPS](images/overlay.jpg)

DUDX FPS comes with an overlay:

- **Drag** it to where you want it.
- **Click** it to change its size: small, medium or large.
- **F9** hides it and shows it again.

The "DUDX FPS" watermark can be dragged and changed in size the same way.

## Disclaimer

- **You use it at your own risk.** It is a third-party program inside an online game, and it has nothing to do with
  KingsIsle Entertainment. 
- **It is free and open source** under the [GPL-3.0](LICENSE). You may use, change and share it, as long as you keep the
  credit and share your source code under the same licence. Copyright (C) 2026 DUDX.

## This fork: changes for the Steam Deck

This is a modified copy of [DUDX FPS by 41Baloo](https://github.com/41Baloo/dudx-fps), changed in December 2026. The current version of this fork is **7**. The changes were made specifically for the **Steam Deck**. All credit for the mod itself goes to its developer. They are not responsible for this version, so please do not report its problems to them.

Most changes are behind the Cargo feature `deck`. Those marked with * apply to every build.

**Drawing**

- The draw thread asks for a flush each time it checks whether the GPU is done.* With DXVK it could otherwise wait for a frame that was never submitted.
- It sleeps for a moment each time it waits, instead of keeping a core busy. Processor and GPU share 15 W on the Deck. It only does so under Wine, where such short sleeps are exact enough.
- It prepares a frame while the GPU still draws the one before.

**Saving power**

- The game makes no more frames than the screen shows. DUDX FPS skips the game's own limiter, so in quiet places the game made frames that were dropped.
- This cap adapts by itself to a frame limit set in SteamOS. It watches how many frames are dropped, slows the game down to what is shown, and speeds it up again step by step.
- The overlay's thread no longer gets caught in an endless loop under Wine.* The likely cause is a request to paint that comes again until it is answered. Together with the Wine server, the loop took almost a whole core.
- The overlay is drawn at most four times a second, and it has a dark backdrop instead of checking all the time how bright the game is behind it.

**Overlay**

- The frame rates start hidden, because SteamOS has its own display. F9 shows them.
- The "DUDX FPS" watermark goes after five seconds.
- The overlay attaches itself to the game again after a change between full screen and a window.

**Game updates** (new in version 7)

- It can keep working after an update of the game.* The original runs with exactly one version of the game. This fork compares a version that it does not know with the one it was made for: the functions it uses or replaces, the shapes of their classes, and the code that its fixed offsets come from. It only runs if all of that is the same.
- Otherwise it stays off, the game plays on without it, and a notice tells you so for 20 seconds:* "DUDX FPS is off: mod update required". You then need a newer `d3d9.dll`.
- This was tested with imitated versions of the game: one with the same code at other addresses, and one for each compared place with a change there. It has not met a real update yet. A change deeper inside the game, in code that is not compared, would go unnoticed.

**Building**

- It also builds on Linux with llvm-mingw: `deck/build.sh`.*
- There are new tests for the frame cap, the overlay's messages, the watermark, the comparison of game versions and the notice.

**Results** on one Steam Deck OLED at 1280x800 with a limit of 90 frames a second, for the whole device. "Before" is an earlier Deck version of this fork, without the frame cap and the fix for the endless loop:

| | Before | Now |
|---|---|---|
| Quiet place | 18.6 W | about 9 W (read from the on-screen display) |
| Crowded Commons | 18.7 W | 16.5 W |

The number of players around differs each time, so these are rough values. Frame limits below 90 are covered by tests, but have not been tried on a Deck yet.

**Install it on the Deck**

1. Close the game.
2. Download [`d3d9.dll`](https://github.com/rm82v6zv2m-lgtm/dudx-fps/releases/latest/download/d3d9.dll) and put it into the game's `Bin` folder. This is the version for the Steam Deck. For a normal PC, take the [original](https://github.com/41Baloo/dudx-fps/releases/latest). The same file is in this repository as [`deck/d3d9.dll`](deck/d3d9.dll), with its [checksum](deck/d3d9.dll.sha256).
3. Set the launch option `WINEDLLOVERRIDES="d3d9=n,b" %command%` in Steam.
4. Run the game in a window. In full screen, the draw thread does not work.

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
2. Download [`d3d9.dll`](https://github.com/41Baloo/dudx-fps/releases/latest/download/d3d9.dll) and put it into the game's `Bin` folder, usually `C:\ProgramData\KingsIsle Entertainment\Wizard101\Bin`.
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

## This fork

This is a copy of [DUDX FPS by 41Baloo](https://github.com/41Baloo/dudx-fps). All credit goes to its developer.

[`deck/d3d9.dll`](deck/d3d9.dll) is currently the **unmodified** file from the developer's [release v0.1.1](https://github.com/41Baloo/dudx-fps/releases/tag/v0.1.1), and the source code here is that of the same release. It is there to test that version on the Steam Deck. The earlier modified version for the Deck is still available as [version 7](https://github.com/rm82v6zv2m-lgtm/dudx-fps/releases/tag/v7).

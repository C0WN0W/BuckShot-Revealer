# 👓 BuckShot-Revealer
Bullet reveals [for](https://en.wikipedia.org/wiki/4) game **Buckshot Roulette**, written in [Rust](https://en.wikipedia.org/wiki/Rust) and [Gd](https://en.wikipedia.org/wiki/Godot_(game_engine))[Script](https://en.wikipedia.org/wiki/The_Script). Instead of reading from memory, the game is build a TCP connection to share information, which is then read by a simple third-party client.

Thank [Big Fat Fish](https://www.deepseek.com/en/) for help me develop this stuff 😇

<img width="1007" height="640" alt="image" src="https://github.com/user-attachments/assets/bdf7872e-bfae-4476-bcac-8b749732941e" />

> Panel is [running](https://en.wikipedia.org/wiki/Running) on a local server

# 🚩 Setup Tutorial
## I. Embed TCP code into the game
1. Download [GodotPCKExplorer](https://github.com/DmitriySalnikov/GodotPCKExplorer)(ui version) in releases.
2. Launch [GodotPCKExplorer](https://github.com/DmitriySalnikov/GodotPCKExplorer), click `File` -> `Split File`, then select the `Buckshot Roulette.exe` (in your game folder).
3. Then you will get a .pck file, drag it into the [GodotPCKExplorer](https://github.com/DmitriySalnikov/GodotPCKExplorer) and click `Extract` -> `Extract All`, extract the game script in any folder.
4. Download the [gdScript sources](https://github.com/C0WN0W/BuckShot-Revealer/tree/main/res), paste and replace the original files into the folder you just extracted.
5. Open GodotPCKExplorer, click `File` -> `Pack or Embed Folder`, then a new window will pop up.
6. Click the "Browse" button and select the whole folder, then click the "Pack" button, place into the game folder to replace the original .pck file.
> No need to repack the game exe, the game can read the .pck file located in the same directory.
## II. Build cheat client
1. Download the buckshot-revealer client sources.
2. Run the [batchfile](https://github.com/C0WN0W/BuckShot-Revealer/blob/main/buckshot-revealer/run.bat) to build the artifacts.
## III. How to use
1. Launch the game with new .pck file.
2. Launch the cheat client.
3. Check the webUI at http://127.0.0.1:29100/
4. Start a [sp](https://en.wikipedia.org/wiki/Single-player_video_game) mode or join a [mp](https://en.wikipedia.org/wiki/Multiplayer_video_game) room.
5. Press **Q** to get the latest bullets sequence (do it in game not in panel or client), then the web panel will refresh automatically.

# ☕ Giv me a [subscribe](https://ko-fi.com/cownow) if u love my works :)

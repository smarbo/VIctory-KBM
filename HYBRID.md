# Victory NVIDIA latest + Belobug input

Based on upstream `trustno1-coder/VIctory-NVIDIA` commit `0f0ada1`. The game
renderer, shaders, DLSS and frame generation are from that commit. The F1 menu
keeps every upstream setting and action. Its footer points to this fork. The
F3 stats box uses the earlier Belobug dashboard artwork; the upstream frame
notice remains in place.

The repository's ignored `victory-settings.txt` was copied from the user's
working upstream release. It selects Series X, 1080p to 1440p, DLSS Balanced,
3x frame generation, 120 frame cap, mouse capture, and the stats panel.

## Launch

From PowerShell, in this repository:

```powershell
Set-ExecutionPolicy -Scope Process -ExecutionPolicy RemoteSigned -Force
.\scripts\play-hybrid.ps1 -Exe 'C:\path\to\game_scarlett_master.exe'
```

Use the script, rather than double-clicking `victory.exe`: the script enables
the hybrid input defaults and uses the upstream renderer settings. F1 saves
its changes to `victory-settings.txt` and restarts through the same hybrid
defaults. No game files are modified.

F2 or backtick toggles captured mouse look. Escape, P, focus loss, or F1
releases it. `VICTORY_MOUSE_SENS` in the settings file controls sensitivity
(default 1); `VICTORY_MOUSE_INVERT_Y=1` inverts the vertical axis. Hybrid
input samples every 4 ms and maps mouse velocity to the right stick through a
short 4 ms filter. This avoids extra interpolation delay while smoothing
between samples.

| Keyboard or mouse | Xbox control |
| --- | --- |
| W/A/S/D | Left stick |
| Mouse while F2 locked, or I/J/K/L | Right stick |
| Left / right mouse button | RT / LT |
| Middle mouse, C, Caps Lock, H | R3 |
| Shift or Enter | A |
| Space or X | X |
| R or Backspace | B |
| F | Y |
| Tab / Q | LB / RB |
| Ctrl | L3 |
| Arrows; E/M/Z/G | D-pad |
| Escape or P | Menu |
| V | View |

## Saved settings and share codes

The upstream F1 menu still owns its settings and actions. The separate share
tool preserves its exact option list while adding Base64 export/import with a
preview before a file is changed:

```powershell
.\scripts\settings.ps1 -Action Show
.\scripts\settings.ps1 -Action Export
.\scripts\settings.ps1 -Action Import
```

The import accepts only settings shown by the upstream F1 menu and the hybrid
input options. It backs up the current file before applying changes. Changes
take effect on the next launch. The tool does not copy game files or paths.
The release ZIP includes `settings.ps1`; next to a standalone EXE it reads
`%LOCALAPPDATA%\victory\victory-settings.txt`, where the EXE saves F1 choices.

The latest release's menu includes its own mouse capture setting. Keep
**MOUSE CAPTURE** on for F2 mouse look; the hybrid launcher uses it only while
F2 is locked. The release's fullscreen and English keyboard settings remain
available.

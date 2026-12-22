# Windows setup

## Everyday use
| To | Do |
|---|---|
| Start and watch | Double-click `C:\SENTIENT\run-sentient.cmd`. A console window starts the server; the town opens in its own Edge window a moment later. |
| Open it again if it's already running | Run `run-sentient.cmd` again; it detects the running server and just opens the window. Or browse to http://127.0.0.1:7878 |
| Stop (saves first) | Press Ctrl+C in the console window, close the console window, or run `C:\SENTIENT\stop-sentient.cmd` |
| Update to the latest version | Run `C:\SENTIENT\update-sentient.cmd` (pulls from GitHub and rebuilds; the town is saved first) |
| Switch between towns | Laboratory → Worlds → Open (Eldercombe `demo`, Ashhaven `main`, Millhaven `heritage`) |
| Desktop shortcut (optional) | `powershell -ExecutionPolicy Bypass -File C:\SENTIENT\create-shortcut.ps1` (add `-StartMenu` for a Start-menu entry too). Not created automatically |
| Spectator mode and sound | Press V in the town view; sound is off until you turn it on in Settings (gear, top right) |

Nothing is installed as a service and nothing starts with Windows.

## Layout
```
C:\SENTIENT\
  run-sentient.cmd  stop-sentient.cmd  update-sentient.cmd  open-sentient.ps1  create-shortcut.ps1
  app\sentient.exe            the built application (UI embedded)
  data\                       your towns (worlds\*.db), logs, settings
  src\                        git checkout of https://github.com/SparshSunilNaik/SENTIENT
  artifacts\                  benchmark results and screenshots from verification
  test-data\                  worlds used for testing and benchmarks (safe to delete)
  browser-profile\            the Edge profile used by the SENTIENT window
```

## Graphics
The laptop's NVIDIA RTX 4050 is unreliable. SENTIENT avoids it in two ways:
1. The renderer uses CPU-backed canvases, which render correctly even when the browser tries to use the GPU (verified in Edge on this laptop with its default GPU path active).
2. `run-sentient.cmd` opens Edge with `--disable-gpu` in a separate profile (`C:\SENTIENT\browser-profile`), so your normal Edge settings are untouched.

To use your default browser instead, set `SENTIENT_BROWSER=default` before running the launcher. If the town ever looks blank, the town view shows a warning and the Laboratory's System panel reports the problem; switch quality to Low and reload.

## Building from source
Installed on the laptop during setup: Rust 1.100 (rustup, MSVC toolchain, user profile), and already present: Visual Studio Build Tools 2026 (MSVC 14.51, Windows SDK 10.0.26100), Node.js 26, Git 2.55.

```
cd C:\SENTIENT\src
powershell -ExecutionPolicy Bypass -File scripts\windows\build.ps1        # web UI + release binary, installs to C:\SENTIENT\app
powershell -ExecutionPolicy Bypass -File scripts\windows\bench.ps1        # benchmarks → C:\SENTIENT\artifacts\bench.json
cargo test --release                                                       # Rust tests
cd web && npm test && node e2e/run.mjs http://127.0.0.1:7878 msedge        # UI unit and end-to-end tests
```

## Viewing from the Mac
The server only listens on 127.0.0.1. To look at it from the Mac, tunnel over SSH instead of opening the firewall:
```
ssh -N -L 7878:127.0.0.1:7878 <user>@<laptop-ip>
```
then browse to http://127.0.0.1:7878 on the Mac.

## Troubleshooting
| Symptom | Fix |
|---|---|
| "SENTIENT has not been built yet" | Run `update-sentient.cmd` or the build script above. |
| "could not listen on 127.0.0.1:7878" | SENTIENT is already running (perhaps started in the background). Run `stop-sentient.cmd`, or just open http://127.0.0.1:7878 |
| The page says the server is not reachable | Start it with `run-sentient.cmd`; check `C:\SENTIENT\data\logs\sentient.log`. |
| Blank or patchy town | Make sure you're using the window opened by `run-sentient.cmd` (GPU disabled). Try Low quality. |
| Interrupted shutdown (power loss) | Just start again: the newest valid snapshot is loaded; at most a few real minutes are lost. Recovery notes appear in the Laboratory. |
| Want a fresh town | Laboratory → Worlds → Start a new town, or `app\sentient.exe new --world NAME --data C:\SENTIENT\data` |
| Check a saved town | `app\sentient.exe check --world NAME --data C:\SENTIENT\data` (read-only; safe while SENTIENT is running) |

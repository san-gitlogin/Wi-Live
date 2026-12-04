# Changelog

## v0.2.2 - 2026-12-04

- **Starting at login no longer looks like malware to security software** (D-13). An
  organisation's endpoint security blocked Wi-Live and alerted on "Run key persistence":
  it ran `reg.exe` to write its login entry on every launch. Now it uses each system's own
  way (macOS: a Login Item in System Settings; Windows: the registry API; Linux: the XDG
  file), writes only when something changes, and never turns itself back on after you
  turn it off in Task Manager, Login Items or your desktop's settings. Still on by
  default, with the switch in Wi-Live's window.
- **The activity log says why a viewer stopped, correctly.** A device that closed its page
  was logged "stopped watching ... (capture)", as if the screen capture had failed: our
  own clean-up on the way out was read as the picture's feed failing. It now says "(left)".
- Test server, for films: a made-up screen per display that moves (`WILIVE_DEMO_FRAMES`,
  Auto and Sharp sizes), and the pretend displays' sizes (`WILIVE_DISPLAY_SIZES`).

## v0.2.1 - 2026-11-26

A fix release: please take it.

- **No more flickering when Screen Recording is not allowed** (owner, 2026-11-26). A
  device watching a Mac that could not record its screen was let in, failed and ended
  every few seconds: the owner's window flipped "watching" on and off, the device between
  live and "not allowed". Now it is refused before it is listed, shows one steady
  "waiting" message, and starts by itself once recording is allowed. A grant macOS kept for
  another signature of Wi-Live is cleared once at start (as HID-Fi Companion does), Allow
  also opens Screen Recording in System Settings, and the window has Restart Wi-Live.
- **The window shows each viewer's picture size.** It was told only when it changed, so a
  picture that kept one size from the start showed "-".
- **The README** has a banner and screenshots (made from a made-up desktop by
  `tools/screenshots.py`, never a real screen).

## v0.2.0 - 2026-11-26

- **Updates by themselves, safely.** Once a day Wi-Live checks for a new version; the
  release's signature is checked against the key built into the app before anything else,
  the download must match the signed list, and on a Mac the new app must carry Wi-Live's
  own certificate. Nothing installs until you choose "Install and restart" in the window.
- **Linux has a tray icon.** "Open Wi-Live" opens the owner's window in your browser
  through a one-time link (this computer only, used once); without a tray host Wi-Live
  says so and keeps working.
- **Sharp shows a Retina or 4K screen at its own size.** Auto stays fast (the long edge
  capped at 1920); Sharp reopens the capture at full size, up to 4K, while you want it.
- **Picture in picture on iPhone** uses iOS's own way, and if a browser refuses it
  (the camera's mini browser can), Wi-Live says so and how to get it.
- **Faster frame pickup:** each new frame is taken the moment the screen capture delivers
  it (56 fps reaching the viewer on a real screen, from 52).
- **Windows:** the app's icon and version in the .exe and the title bar.
- **Every faded control answers its first click or tap**, on desktops too.
- **Measured honestly:** the latency probe now reads a two-row, self-checking time strip,
  sets aside frames the browser had already replaced, and a real-screen probe measures
  the installed app end to end (docs/DECISIONS.md D-07, D-10).


## v0.1.0 - 2026-11-26

The first public build. Your computer's screen, sound and microphone on any phone,
tablet or computer in your home network, in its browser.

- **Fast.** Hardware H.264 over WebRTC; every frame shown the moment it is decoded
  (playout delay 0). Capture to screen on this machine, measured across every display
  phase: 1080p60 p50 19-20 ms, p99 27-28.5 ms (tests/latency).
- **Private.** Only devices you allow watch: pair once by comparing a six-digit code,
  allow on the computer. Every session proves the device's key; the page checks the
  media is your computer's. Live mark in the menu bar while anyone watches. End, remove,
  pause: one tap each. Activity log on the computer only.
- **Watch it your way.** Every display, or all at once as screens shaped like the real
  ones (grid, row, column, focus; drag to arrange). Pinch, scroll and keyboard zoom.
  Picture: Auto, Sharp, Smooth or Saver. Picture in picture, snapshots, shortcuts.
- **Phones.** QR code to open; remembered after the first time; iPhone full screen;
  Add to Home Screen; controls clear of the notch. Works back to iOS 12.2 Safari.
- **Tested** on macOS, Windows 11 (VM) and Linux ARM64 (VM), and in CI on macOS,
  Windows and Linux: unit, security, tampering, phones (WebKit), every screen size,
  endurance (memory trend, restarts, network stalls) and latency.

Known: the page is plain http (media encrypted; trusted https is next, and with it
talk back). Linux has no tray yet (it serves and prints its address). No in-app
updates yet: download new versions from Releases.

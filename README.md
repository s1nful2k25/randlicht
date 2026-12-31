# Randlicht

**English** · [Deutsch](https://github.com/s1nful2k25/randlicht/blob/main/README.de.md)

Randlicht matches the LEDs behind one or two monitors to the colors along their edges. It runs on Windows and macOS and streams RGB values to a single WLED controller over your local network. Each display has its own LED layout, brightness and black bar detection.

[Download for Windows x64](https://github.com/s1nful2k25/randlicht/releases/latest/download/Randlicht.exe) · [Download for macOS Universal](https://github.com/s1nful2k25/randlicht/releases/latest/download/Randlicht-macOS-Universal.zip) · [Releases and checksums](https://github.com/s1nful2k25/randlicht/releases)
[Android TV · APK](https://github.com/s1nful2k25/randlicht/releases/latest/download/Randlicht-TV.apk) · [MS2130 USB · YUY2 640 × 480 @ 30 FPS · Experimental](https://github.com/s1nful2k25/randlicht/tree/main/tv)


## Install

| Platform | Getting started | Settings |
| --- | --- | --- |
| Windows 10 or 11 x64 | Save `Randlicht.exe` in a writable folder and run it. Requires Direct3D 11 and the Edge WebView2 runtime. | `Randlicht.json` next to the executable |
| macOS 13 or later, Apple Silicon and Intel | Unzip the download, move `Randlicht.app` to Applications and allow screen recording and local network access. | `~/Library/Application Support/Randlicht/Randlicht.json` |

The Windows executable is unsigned. The macOS app is ad hoc signed and has not been notarized by Apple. The interface is currently in German. The steps below use the labels you will see in the app.

## Set up the lights

1. **Configure WLED.** In *Config → LED Preferences*, enter the GPIO and length for each output. Start the first at index 0 and the second immediately after it. For example, if the first strip has 100 LEDs, the second starts at 100. Enable real-time reception for the whole strip and disable live override. Randlicht uses DDP on UDP port 4048 and the WLED state API on HTTP port 80.
2. **Map your monitors.** Enter the controller’s local IPv4 address and select one or two outputs. Choose a monitor for each. Click the numbers around each preview to enter the number of individually addressable LEDs along each edge. Use zero for an empty edge. Count each corner LED once.
3. **Set the strip direction.** Face the screen and follow the arrows from the strip’s data input. Click the starting corner, choose the direction and set the offset. The offset counts LED positions from that corner to the actual first LED. Clicking a corner resets it to zero.
4. **Check the layout with Lichttest.** The first output turns red and the second blue. Next, the top, right, bottom and left edges light up red, green, blue and yellow respectively. A white dot moves along the strip. The test lasts ten seconds and caps software brightness at 35%.
5. **Click Live starten** to start syncing. Change the brightness of either output independently during playback. Stop streaming before editing the physical layout.

Valid changes are saved automatically. Keep your JSON file when updating. If a legacy `Randlicht.ini` exists alongside the executable and no JSON file is present, Randlicht imports the settings on first launch.

## Profiles

Select a preset and open **Profil anpassen** to customize it. Each profile remembers brightness per output. All profiles share the controller address, monitor assignment and strip layout.

| Preset | Target FPS | Edge depth | Smoothing | Black threshold | Black bar detection |
| --- | ---: | ---: | ---: | ---: | --- |
| Allround | 60 | 7% | 20% | 5 | On |
| Gaming | 60 | 5% | 0% | 3 | Off |
| Filme (movies) | 60 | 12% | 40% | 8 | On |
| Arbeiten (work) | 30 | 8% | 60% | 5 | Off |

- **Randtiefe** controls how far sampling extends into the image from each edge. A shallow strip follows small details near the border.
- **Glättung** softens color changes over time. At 0% the new color takes effect immediately.
- **Schwarzschwelle** turns a zone black when all three RGB channels are at or below the threshold.
- **Schwarze Balken erkennen** looks for matching dark borders on opposite sides of each display. It moves the sampling zones to the active picture and measures edge depth from there. It handles letterboxing and pillarboxing from roughly 1.6% to 24% per edge. Very dark scenes or windowed video can confuse detection. Turn it off for that profile if needed.

## Background operation

On Windows, left-click the tray icon to open settings or right-click for the menu. On macOS, use the display icon in the menu bar. Closing the window keeps the app running when the icon is available. Choose **Ausgabe stoppen** to stop syncing or **Beenden** to quit.

**Autostart** starts the last profile at sign-in using the Windows Run key or a macOS LaunchAgent. If you move the app, switch autostart off first and re-enable it at the new location. Launching the app manually opens settings without starting a stream.

During live playback, Randlicht temporarily turns off the WLED background effect. When the computer or displays sleep, the stream pauses and the LEDs go dark by the WLED real-time timeout. Randlicht reconnects on wake if streaming was active. A manual stop stays in effect. Quitting normally restores a previously enabled background effect. After a crash it can remain off.

### Memory use in the background

Since v0.4.1, signing in with autostart enabled leaves the settings web view unloaded. Opening settings creates the web view on demand. Closing or minimizing the window releases it while capture, streaming and the tray menu continue running. Reopening settings restores the current profile and stream status.

## Performance and privacy

Rust handles sampling, color filtering and DDP output. Windows uses a Direct3D compute shader with Desktop Duplication. macOS uses ScreenCaptureKit and downsized frames. Randlicht averages 64 samples per LED. It does not save screenshots. Only the LED colors, DDP control data and local WLED state requests go to the controller.

- The Windows executable is about **850 KiB**. The universal Mac ZIP is about **1 MiB**. The interface uses the system web view, which also consumes memory at runtime.
- At 60 FPS the frame interval is **16.7 ms**. With 180 LEDs the RGB values and DDP header take 550 bytes per frame, or about **33 kB/s** before network overhead.
- Run **Profil anpassen → Leistung testen** for a five-second benchmark on your displays. It measures local processing of new frames. Total latency also includes capture timing, networking, WLED processing and LED refresh. Static desktops may only produce a single new frame.

If playback stutters, try 45 or 30 FPS. Check WLED color order if the test colors are wrong. Protected video may appear black, and HDR colors may differ.

## Build and test

Install stable Rust. Windows builds require the MSVC toolchain and Windows SDK. On macOS, install the Xcode Command Line Tools.

~~~sh
cargo test --locked
cargo build --release --locked
~~~

The binary is in `target/release`. On macOS, `sh Mac-Start.command` builds and launches the local architecture. To build the universal app, install both Rust targets and run `bash macos/package.sh`.

| Command-line option | Purpose |
| --- | --- |
| `--console`, `--list`, `--setup` | Open the console menu, list displays or configure the layout |
| `--run`, `--test`, `--bench` | Start streaming, run the LED test or benchmark locally |
| `--autostart` | Start the last profile in the background |
| `--enable-autostart`, `--disable-autostart` | Enable or disable launch at sign-in |
| `--config FILE` | Append after a mode to use a specific configuration file |

## Releases

[GitHub Actions](https://github.com/s1nful2k25/randlicht/actions/workflows/build.yml) builds and tests Windows, macOS and Android TV on every push to `main`. To publish a new version, bump the package version in `Cargo.toml`, run `cargo check` to refresh `Cargo.lock` and push both files with your changes. After all builds pass, the workflow creates the version tag and publishes all three downloads, documentation, notices and SHA-256 checksums.

Existing releases keep their original assets. Versions such as `0.5.0-beta.1` become prereleases. Manual runs only produce workflow artifacts.

[WLED multi-output guide](https://kno.wled.ge/features/multi-strip/) · [DDP](https://kno.wled.ge/interfaces/ddp/) · [Desktop Duplication](https://learn.microsoft.com/en-us/windows/win32/direct3ddxgi/desktop-dup-api) · [ScreenCaptureKit](https://developer.apple.com/documentation/screencapturekit/capturing-screen-content-in-macos)

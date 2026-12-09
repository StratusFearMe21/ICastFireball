# I Cast Fireball

A first-person terminal game about a wizard whose muffins have gone missing. Clear two goblin-infested castle floors, explore the gallery, and face Sir Holy.

## Run

From the repository root, run `cargo run --locked`. The game opens its own Alacritty-backed Ratatui window. The default character grid is 160×40 and fits the window. The red bar shows health, and the wizard’s hands show whether a muffin is held. All four floors use Bevy and Avian3D on desktop and in the browser. Jump height affects where arrows travel and whether a firebolt hits Sir Holy.

The Cargo path dependency points to `~/PersonalProjects/bevy_ratatui` in this checkout. That fork uses a sibling `ratatui-alacritty-next` checkout. Adjust the path in `Cargo.toml` if the repositories live elsewhere.

Cargo runs load the fonts, images, and Ogg Vorbis audio from the repository's `assets/` directory. When distributing a desktop executable, place that directory beside the executable as `assets/`.

The terminal and egui menus share two fonts loaded from [`assets/fonts`](assets/fonts) at startup. Fireball Mono is a subset of FiraCode Nerd Font Regular 3.5.1. Fireball Symbols supplies two fallback glyphs from GNU Unifont 18.0.02. Both subsets use the same fixed-width cell, baseline, and line height. The font license notices are in [`assets/licenses`](assets/licenses). To regenerate the subsets, run `python3 scripts/subset-fonts.py /path/to/FiraCodeNerdFont-Regular.ttf /path/to/unifont-18.0.02.otf` from the repository root with FontTools installed. The generated fonts are checked in, so regular builds need no font tools.

## Desktop packages

Run `just package` from the repository root on Linux to produce the desktop archives and Android APK. You can also build each separately.

| Command | Archive | Contents |
| --- | --- | --- |
| `just package-windows` | `dist/i-cast-fireball-windows.zip` | A 64-bit Windows executable, command-line launcher, MinGW runtime DLLs and game assets |
| `just package-linux` | `dist/i-cast-fireball-linux.zip` | An AppImage for the Linux builder’s architecture with the game assets and an ALSA fallback |

Both commands use `zip` and `flock`. Windows packaging requires the `x86_64-pc-windows-gnu` Rust target and a MinGW-w64 toolchain. Set `MINGW_BIN` if the DLLs live outside `/usr/x86_64-w64-mingw32/bin`. Linux packaging uses Docker Buildx and the two local backend checkouts described above.

## Android

Install `cargo-ndk`, an Android NDK (r28 or newer), SDK Platform 36, Build Tools 36.0.0, and a JDK. The packaging script also uses `zip` and `flock`. Set `ANDROID_HOME` to the SDK directory. Run these commands from the repository root.

```sh
rustup target add aarch64-linux-android x86_64-linux-android
just package-android
adb install -r dist/i-cast-fireball-android.apk
```

The APK bundles the game assets and ARM64 and x86-64 libraries. It requires Android 8.0 (API 26) or newer and OpenGL ES 3.0. The package uses a local debug signing key stored in `dist/.android-debug.keystore`.

## Browser

With Trunk installed, run these commands from the repository root.

```sh
rustup target add wasm32-unknown-unknown
trunk serve --locked
```

Open the served URL and click **Play I Cast Fireball** to enable audio and focus the terminal. The browser needs WebGL 2. Use `trunk build --release --locked` to produce the distributable site in `dist/site/`.

From the repository root, `just build-web` builds the site for `/theog/` in `dist/web/`. To build and deploy to K3s in the current kubectl context, run `just push-web NODE_IP [NODE_IP ...]`. The [web chart](helm/i-cast-fireball-web/README.md) also covers registry-based installs.

## Controls

Android and mobile browsers show touch controls. Drag the joystick to move, swipe across the game view to aim, and hold **Cast** to fire. **Jump** dodges in the movement direction. **Eat** appears when you hold a muffin and **Open** appears in the gallery. Tap **Pause** to access the touch tutorial.

| Action | Control |
| --- | --- |
| Start, skip the intro, continue, or revive | Enter |
| Move forward, backward, or strafe | W, S, A, D |
| Turn | Mouse movement or left/right arrow keys |
| Cast firebolts | Hold left mouse or F |
| Jump and dodge in the movement direction | Space |
| Eat a held muffin and restore full health | Right mouse or R |
| Open the gallery archway | E while nearby |
| Open the tutorial | Tutorial in the pause menu, or T |
| Close the tutorial | Escape or T |
| Open or close the pause menu in any scene | Escape outside the tutorial |

The pause menu offers **Resume**, **Tutorial**, **Enhancements**, and **Return to Title**. In **Enhancements**, turn on **Better Characters** to draw artwork with full blocks and use Unicode shading for the 3D view. The setting starts off. Desktop builds also have **Quit Game**.

**Resolution** scales both dimensions of the gameplay grid. Choose **1×**, **2×**, or **4×** for 160×40 through 640×160 cells. Smaller windows display a downsampled view. Title screens and cutscenes use their original text layout.

One goblin on each combat floor carries a muffin. Walk over the drop before it disappears. Holding a muffin leaves one hand free and doubles the time between casts.

## Edit the castle floors

Open an SVG from [`assets/levels`](assets/levels) in Inkscape. One SVG user unit equals one game unit, with positive game Z pointing up. The picture is the level layout, so moving or rotating an object on the canvas changes its placement in both games.

| Layer | Editable objects |
| --- | --- |
| Walls | Straight-segment paths with bevel joins and butt caps. The stroke width is the wall thickness. Square-corner rectangles also work for standalone obstacles. |
| Player Spawn | One circle or ellipse. Its center is the player start. |
| Enemy Spawns | Circles or ellipses labeled `Ranger`, `Paladin`, or `Knight` in Object Properties. Their centers are the spawn points. |
| Doors | Circles whose center and radius define the door trigger. |
| Paintings | Thin, square-corner rectangles. Set the object label to an existing gallery image filename and `data-height` to the painting's height in the XML Editor. Rotate the rectangle 180° to turn the painting around. |

Use the Node tool to move a shared corner. Leave a gap between wall runs for openings. Paths accept straight SVG commands (`M`, `L`, `H`, `V`, and `Z`, including relative forms). You can move, rotate, or uniformly scale a path or its group.

Save as Inkscape SVG to preserve the object labels, and keep the gameplay layers at the top level. Both games read `assets/levels` each time you enter a floor. In the Rust build, fix a missing or invalid SVG and select Retry on the loading screen. Desktop edits take effect the next time the floor loads. For a browser build, update the served asset files. On Android, the files are read from the installed APK assets.

## Verify

```sh
cargo test --locked
cargo build --locked --target wasm32-unknown-unknown
```

The gameplay tests run movement and collision with Avian3D colliders on Bevy's 60 Hz schedule. They cover combat, floor transitions, revival, and the final encounter.
The rendering tests check glyphs and foreground colors against reference frames, including the current castle layouts.

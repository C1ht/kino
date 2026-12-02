# Kino

A native Jellyfin client written in Rust. No Electron, no Tauri, no web view.

- **UI:** [egui](https://github.com/emilk/egui) on OpenGL, painted to match the design in `design/`.
- **Playback:** [libmpv](https://mpv.io) (FFmpeg + libass) through its OpenGL render API. Kino
  tells the server it can direct play every container and codec, so files stream untouched:
  HEVC/AV1/VP9/H.264/MPEG-2/ProRes, HDR10/Dolby Vision (tone-mapped), TrueHD/DTS-HD/E-AC3/FLAC/Opus,
  and ASS/PGS/SRT/VobSub subtitles.
- **Runtime dependencies:** `libmpv` and the C runtime. OpenGL, Wayland and X11 are loaded on demand;
  TLS (rustls) and image decoding are compiled in.

## Build

Requires Rust 1.85+ (edition 2024).

### Linux

```sh
# Arch: pacman -S mpv     Debian/Ubuntu: apt install libmpv-dev     Fedora: dnf install mpv-libs-devel
cargo build --release
./target/release/kino
```

### macOS

```sh
brew install mpv
cargo build --release     # build.rs finds /opt/homebrew/lib automatically
```

To ship an app bundle, copy `libmpv.2.dylib` and its dependencies into the bundle (e.g. with
`dylibbundler`).

### Windows (MSVC)

1. Download a libmpv dev build (for example `mpv-dev-x86_64-*.7z` from
   shinchiro's mpv-winbuild-cmake releases) and extract it to `./mpv`.
2. Create an import library from the `.def` file:
   `lib /def:mpv\mpv.def /name:libmpv-2.dll /out:mpv\mpv.lib /MACHINE:X64`
3. `cargo build --release`, then put `libmpv-2.dll` next to `kino.exe`.

Set `MPV_LIB_DIR` to point the linker somewhere else.

## Using it

On first launch Kino looks for Jellyfin servers on your network (UDP 7359). You can also type an
address. Sign in with a password or a Quick Connect code. Press `?` anywhere for keyboard shortcuts.

Settings and sign-ins live in `~/.config/kino/config.json` (`%APPDATA%\Kino` on Windows,
`~/Library/Application Support/Kino` on macOS). Artwork is cached in the platform cache directory.

**Hardware decoding** defaults to `auto-copy-safe`, which works on every GPU setup, including
hybrid laptops where the decoder and the display are on different GPUs. Settings → Playback has
zero-copy and software-only options.

## Layout

```
src/
  main.rs        window setup
  app.rs         navigation, actions, shortcuts, toasts, overlays
  player.rs      playback sessions: PlaybackInfo, mpv, reporting, tracks, trickplay, up next
  mpv.rs         hand-written libmpv FFI (client + render API)
  video.rs       GL targets for the video and the glass blur
  jf/            Jellyfin API client, DTOs, LAN discovery
  images.rs      threaded artwork loader with disk cache
  config.rs      settings and saved sign-ins
  ui/            theme tokens, icons, widgets, header, overlays, one file per screen
design/          the original mockups (HTML + rendered PNGs)
assets/fonts/    Inter (SIL OFL 1.1)
```

## Development hooks

Environment variables for testing, all optional:

| Variable | Effect |
| --- | --- |
| `KINO_ROUTE=films\|series\|collections\|settings\|connect\|users\|search:<q>\|title:<id>\|series:<id>\|person:<id>` | open a screen on launch |
| `KINO_PLAY=<item id>` | start playback on launch |
| `KINO_SHOT=out.png` `KINO_SHOT_AFTER=5` | save a screenshot after N seconds and exit |
| `KINO_FORCE_CONTROLS=1`, `KINO_PLAYER_MENU=1`, `KINO_SCRUB=0.4` | pin player UI states for screenshots |
| `KINO_MPV_LOG=1` | print mpv's log |

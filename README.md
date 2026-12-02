# Kino

A native Jellyfin client written in Rust. No Electron, no Tauri, no web view.

- **UI:** [egui](https://github.com/emilk/egui) on OpenGL, painted to match the design in `design/`.
- **Playback:** [libmpv](https://mpv.io) (FFmpeg + libass) through its OpenGL render API. Kino
  tells the server it can direct play every container and codec, so files stream untouched and the
  server never converts unless you ask it to (or set a bitrate cap).
  - Verified against a Jellyfin 12.4 server: HEVC 10-bit 4K (SDR and HDR10, tone-mapped), AV1,
    VP9 (incl. 4:4:4), H.264, MPEG-2, ProRes 4:4:4 · TrueHD, DTS, E-AC3 5.1, AC3, FLAC 5.1, Opus,
    Vorbis, AAC, MP2, 24-bit PCM · MKV, MP4, WebM, MPEG-TS, MOV · SRT (embedded and external),
    ASS, mov_text subtitles · server-side HLS conversion as a fallback.
  - Expected to work through the same FFmpeg/libass path but not tested yet: Dolby Vision,
    DTS-HD MA, PGS and VobSub subtitles.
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
| `KINO_STATS=1` | print mpv frame-drop statistics every 5 s |
| `KINO_SCRIPT=file` | replay input (`wait`, `click X Y`, `clickc DX DY`, `key Name`, `text …`, `shot PATH`, `quit`) for end-to-end tests |

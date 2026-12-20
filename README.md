<div align="center">

<img src="assets/icons/kino-icon-dark.svg" alt="" width="96">

# Kino

**A fast, native desktop client for [Jellyfin](https://jellyfin.org).**<br>
Written in Rust with egui and libmpv. No Electron, no Tauri, no web view.

[![Release](https://img.shields.io/github/v/release/c1ht/kino?style=flat-square&color=f5b971)](https://github.com/c1ht/kino/releases/latest)
[![Build](https://img.shields.io/github/actions/workflow/status/c1ht/kino/build.yml?branch=main&style=flat-square)](https://github.com/c1ht/kino/actions/workflows/build.yml)
[![License](https://img.shields.io/github/license/c1ht/kino?style=flat-square)](LICENSE)
![Platform](https://img.shields.io/badge/platform-Linux-informational?style=flat-square)

<img src="design/screens/00_Home.png" alt="Kino home screen" width="900">

<sub>Home screen from the design reference. The titles shown are placeholders.</sub>

</div>

## About

Kino is a desktop Jellyfin client that feels like a native app. The interface is drawn with
[egui](https://github.com/emilk/egui) on OpenGL, and video goes through [libmpv](https://mpv.io)'s
render API, so FFmpeg and libass decode it.

Kino tells the server it can direct play every container and codec. Files stream untouched, and the
server only converts when you ask it to or when you set a bitrate cap.

### Features

- **Direct play everything mpv plays.** That includes HEVC 10-bit 4K with HDR10 tone-mapping, AV1,
  VP9 4:4:4, TrueHD, DTS, E-AC3 and full ASS subtitle styling.
- **Hardware decoding by default.** The default mode, `auto-copy-safe`, also works on hybrid laptops
  where the decoder and the display are on different GPUs.
- **The whole library.** Home, Films and Series, plus collections, people, search, filters by genre
  and year, sorting, and grid or list views.
- **A full player.** Trickplay thumbnails while scrubbing, chapters, audio and subtitle menus,
  and progress reported to the server as you watch.
- **Skip intros, jump to the next episode at the credits.** Kino uses the server's intro and outro
  markers (from a plugin such as [Intro Skipper](https://github.com/intro-skipper/intro-skipper)),
  and falls back to chapters named *Intro*, *Opening*, *OP*, *Credits*, *Ending* or *ED*.
- **Server discovery.** Kino finds Jellyfin servers on your network automatically. You can sign in
  with a password or Quick Connect, and keep several profiles with a *Who's watching* screen.
- **Keyboard first.** Every screen can be driven from the keyboard; press <kbd>?</kbd> anywhere for
  the list.
- **Few dependencies.** It's one binary that needs only libmpv and the C runtime. TLS and image
  decoding are compiled in, and OpenGL, Wayland and X11 are loaded when needed.

<table>
  <tr>
    <td><img src="design/screens/01_Film_detail.png" alt="Film detail"></td>
    <td><img src="design/screens/02_Player.png" alt="Player"></td>
  </tr>
  <tr>
    <td><img src="design/screens/04_Series_detail.png" alt="Series detail"></td>
    <td><img src="design/screens/10_Player,_tracks_menu_and_scrubbing.png" alt="Player with tracks menu and trickplay"></td>
  </tr>
</table>

## Installation

Prebuilt x86_64 packages are attached to every
[release](https://github.com/c1ht/kino/releases/latest). Each one needs `libmpv`, which the package
manager pulls in for you.

| Distribution | Package | Install |
| --- | --- | --- |
| Arch Linux, CachyOS, EndeavourOS, Manjaro | `kino-bin-*.pkg.tar.zst` | `sudo pacman -U kino-bin-*.pkg.tar.zst` |
| Debian, Ubuntu, Linux Mint, Pop!_OS | `kino_*_amd64.deb` | `sudo apt install ./kino_*_amd64.deb` |
| Fedora, openSUSE, RHEL-compatible | `kino-*.x86_64.rpm` | `sudo dnf install ./kino-*.rpm` / `sudo zypper install ./kino-*.rpm` |
| Anything else | `kino-*-x86_64-linux.tar.gz` | extract and run `./kino` (install `libmpv` yourself); see below to add it to your app launcher |

To add the tarball build to your app launcher, run this from the extracted folder:

```sh
install -Dm755 kino ~/.local/bin/kino
install -Dm644 kino.svg ~/.local/share/icons/hicolor/scalable/apps/kino.svg
sed "s|^Exec=kino|Exec=$HOME/.local/bin/kino|" kino.desktop > ~/.local/share/applications/kino.desktop
```

The release notes list the minimum glibc version each build needs. You can check yours with
`ldd --version`.

### Building from source

You need Rust 1.85 or newer (edition 2024) and the libmpv development files.

```sh
# Arch:          sudo pacman -S mpv rust
# Debian/Ubuntu: sudo apt install libmpv-dev cargo
# Fedora:        sudo dnf install mpv-libs-devel cargo
git clone https://github.com/c1ht/kino
cd kino
cargo build --release
./target/release/kino
```

On Arch you can also build a package straight from the latest tag:
`cd packaging/arch && makepkg -si`.

<details>
<summary><b>macOS and Windows</b> (untested)</summary>

**macOS**

```sh
brew install mpv
cargo build --release     # build.rs finds /opt/homebrew/lib automatically
```

To ship an app bundle, copy `libmpv.2.dylib` and its dependencies into it, for example with
`dylibbundler`.

**Windows (MSVC)**

1. Download a libmpv dev build, for example `mpv-dev-x86_64-*.7z` from shinchiro's
   mpv-winbuild-cmake releases, and extract it to `./mpv`.
2. Create an import library:
   `lib /def:mpv\mpv.def /name:libmpv-2.dll /out:mpv\mpv.lib /MACHINE:X64`
3. Run `cargo build --release`, then put `libmpv-2.dll` next to `kino.exe`.

Set `MPV_LIB_DIR` to point the linker at libmpv somewhere else.

</details>

## Usage

On first launch Kino looks for Jellyfin servers on your network (UDP 7359). You can also type an
address yourself. Sign in with a password or a Quick Connect code, and you're in.

### Keyboard shortcuts

| Browsing | | Player | |
| --- | --- | --- | --- |
| Search | <kbd>/</kbd> | Play / pause | <kbd>Space</kbd> <kbd>K</kbd> |
| Home · Films · Series | <kbd>1</kbd> <kbd>2</kbd> <kbd>3</kbd> | Back / forward 10 s | <kbd>←</kbd> <kbd>→</kbd> or <kbd>J</kbd> <kbd>L</kbd> |
| Move between cards | arrow keys | Previous / next chapter | <kbd>Shift</kbd> + <kbd>←</kbd> <kbd>→</kbd> |
| Open · Back | <kbd>Enter</kbd> · <kbd>Backspace</kbd> | Volume · Mute | <kbd>↑</kbd> <kbd>↓</kbd> · <kbd>M</kbd> |
| Grid or list view | <kbd>V</kbd> | Full screen | <kbd>F</kbd> |
| Settings | <kbd>,</kbd> | Subtitles on/off · Tracks menu | <kbd>C</kbd> · <kbd>S</kbd> |
| Play · From the beginning | <kbd>P</kbd> · <kbd>Shift</kbd>+<kbd>P</kbd> | Next episode | <kbd>N</kbd> |
| Watched · Watchlist · Info | <kbd>W</kbd> · <kbd>A</kbd> · <kbd>I</kbd> | Close player | <kbd>Esc</kbd> |

### Configuration

Settings and saved sign-ins are kept in `~/.config/kino/config.json`, and artwork is cached in
`~/.cache/kino`. Everything can be changed in the app under **Settings** (<kbd>,</kbd>).

Under **Settings → Playback** you can switch hardware decoding from the default `auto-copy-safe` to
zero-copy (faster on single-GPU systems) or software only.

### Format support

| | Verified against a Jellyfin server |
| --- | --- |
| **Video** | HEVC 10-bit 4K (SDR and HDR10, tone-mapped), AV1, VP9 (incl. 4:4:4), H.264, MPEG-2, ProRes 4:4:4 |
| **Audio** | TrueHD, DTS, E-AC3 5.1, AC3, FLAC 5.1, Opus, Vorbis, AAC, MP2, 24-bit PCM |
| **Containers** | MKV, MP4, WebM, MPEG-TS, MOV |
| **Subtitles** | SRT (embedded and external), ASS, mov_text |

These should work through the same FFmpeg and libass path but haven't been tested yet: Dolby Vision,
DTS-HD MA, and PGS and VobSub subtitles. Server-side HLS conversion is used as a fallback.

## Development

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
packaging/       desktop entry, .deb/tarball script, RPM spec, PKGBUILDs
assets/icons/    app icon and logo mark (SVG), window icon (PNG)
assets/fonts/    Inter (SIL OFL 1.1)
```

### Test hooks

These environment variables are all optional. They let you test Kino against a real server without
clicking through it by hand.

| Variable | Effect |
| --- | --- |
| `KINO_ROUTE=films\|series\|collections\|settings\|connect\|users\|search:<q>\|title:<id>\|series:<id>\|person:<id>` | open a screen on launch |
| `KINO_PLAY=<item id>` | start playback on launch |
| `KINO_SHOT=out.png` `KINO_SHOT_AFTER=5` | save a screenshot after N seconds and exit |
| `KINO_FORCE_CONTROLS=1`, `KINO_PLAYER_MENU=1`, `KINO_SCRUB=0.4` | pin player UI states for screenshots |
| `KINO_MPV_LOG=1` | print mpv's log |
| `KINO_STATS=1` | print mpv frame-drop statistics every 5 s |
| `KINO_SCRIPT=file` | replay input (`wait`, `click X Y`, `clickc DX DY`, `key Name`, `text …`, `shot PATH`, `quit`) for end-to-end tests |

### Contributing

Bug reports and pull requests are welcome. When reporting a playback problem, please include the
output of `KINO_MPV_LOG=1 kino` and the file's **Media info** (<kbd>I</kbd>).

## License

Kino is licensed under the [Apache License 2.0](LICENSE). The bundled Inter font is under the
[SIL Open Font License 1.1](assets/fonts/OFL.txt).

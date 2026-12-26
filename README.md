<p align="center">
  <img src="assets/logo.png" alt="Iruka" width="112">
</p>

<h1 align="center">Iruka</h1>

<p align="center">
  A light, native YouTube client for Linux, Windows and Android.<br>
  No browser, no ads, no tracking.
</p>

<p align="center">
  <a href="https://github.com/SmolSame/iruka/releases/latest"><b>Download</b></a> ·
  <a href="README.vi.md">Tiếng Việt</a> ·
  <a href="https://github.com/SmolSame/iruka/issues">Report a problem</a>
</p>

<p align="center">
  <img src="docs/screenshots/watch.png" alt="Watching a film in Iruka" width="780">
</p>

Iruka (イルカ, *dolphin*) plays YouTube in an app of its own: the interface is drawn on the
graphics card and the film goes straight through [mpv](https://mpv.io), so there is no
browser engine running underneath. It grew out of
[Stream Tube](https://github.com/Avaneesh-Inamdar/Stream-Tube-Desktop) by Avaneesh Inamdar
and keeps everything that app can do.

> Iruka is young. It has mostly run on one Linux computer; Windows and Android have had far
> less testing. Please [open an issue](https://github.com/SmolSame/iruka/issues)
> when something breaks.

## Download

Get the files from the [latest release](https://github.com/SmolSame/iruka/releases/latest); `…` stands for its version.

| System | File | How |
| --- | --- | --- |
| **Windows 10/11** (64-bit) | `Iruka-…-setup.exe` | Run it. Installs for your user, no administrator needed |
| Windows, without installing | `Iruka-…-windows-x64.zip` | *Extract all*, then open `iruka.exe` |
| **Any Linux** (x86_64) | `Iruka-…-x86_64.AppImage` | `chmod +x` it and run it. Nothing else to install |
| Debian, Ubuntu, Mint | `iruka_…_amd64.deb` | `sudo apt install ./iruka_*_amd64.deb` |
| Fedora, openSUSE | `iruka-….x86_64.rpm` | `sudo dnf install ./iruka-*.x86_64.rpm` |
| Arch and others | `Iruka-…-linux-x86_64.tar.gz` | Install `mpv`, unpack, run `./install.sh` |
| **Android 8.0+** | `Iruka-Android-….apk` | Open it on the phone and allow installing from that app |

- **Windows may warn about an unknown publisher**, because the installer isn't signed with a
  paid certificate: choose *More info → Run anyway*. To be sure of a file, check it first
  ([how](#checking-a-download)).
- Downloading videos above 360p needs yt-dlp and FFmpeg. Iruka offers to fetch both the first
  time.
- If you have Stream Tube, Iruka starts with a copy of its history, subscriptions and sign-in.
  Stream Tube itself stays as it is.

## What is different here

**A seek bar made of water.** The part you've watched ripples while the film plays and calms
down when it stops. Seeking, pausing and changing the volume answer with a drop of water.
The controls sit under the film, not on it.

**It moves.** The film flies between the page, theater mode, fullscreen and the mini player,
and pages and tabs come in from the side they are on. It can all be turned down or off.

**Looks to choose from.** 14 themes, light and dark, any accent colour and font, rounder or
sharper corners. Liquid glass with its own blur, bend and rainbow, and light from the edges of the
film on the page around it, on Linux, Windows and Android alike. On Linux it can also take the
colours of the [Caelestia](https://github.com/caelestia-dots) desktop.

<p align="center">
  <img src="docs/screenshots/look.png" alt="Choosing a look" width="780">
</p>

**Light on the computer.** *Settings → Performance* has three levels, from everything on to the
lightest. On Linux with an AMD or Intel graphics chip, the decoded film goes to the screen without
being copied through memory.

**Your own Home.** Signed in, the tabs over Home are the ones YouTube makes for your account.
On the computer you can also let Iruka use the YouTube sign-in of a Firefox-family browser
(Firefox, Floorp, Zen, LibreWolf). Home and the videos beside a film are then the ones youtube.com
picks for you. It asks nothing of the browser until you press the button.

**YouTube links open here.** On Linux, *Settings → General → Open YouTube links in Iruka* takes
links clicked in chats and terminals and passes all others on to your browser. For links inside
the browser there is a small [userscript](userscript/iruka.user.js), installed from the same page
in three steps, on Windows and Linux. Chrome and Edge keep userscripts still until *Allow user
scripts* is turned on for Violentmonkey: the third step tells you whether it works.

**It takes turns with [Fuka](https://github.com/SmolSame/fuka-music)**, the music player: start a
video and the music pauses, and the other way round.

## What it can do

- **No ads.** The app plays the film itself, so ads are never loaded. Sponsor reads are skipped with
  [SponsorBlock](https://sponsor.ajay.app); [DeArrow](https://dearrow.ajay.app) titles and
  [Return YouTube Dislike](https://returnyoutubedislike.com) are built in
- **With or without an account.** Subscriptions, history and playlists can stay on your computer.
  Signed in, Home, subscriptions, likes, comments and history are your account's
- Search, Shorts, live streams with chat, playlists, channels, comments, chapters, captions you can style
- Up to 4K, AV1/VP9/H.264, 0.25× to 4× speed, audio only, picture-in-picture, several tabs
- Downloads as video or audio, subtitles and transcripts
- Hide Shorts, comments, watched videos and channels you don't want to see
- Block a subject, not just a word: block "kpop" and BLACKPINK goes too. Iruka looks each keyword up on
  YouTube, without your account, and lists the names it found so you can take out the wrong ones. It
  won't catch everything
- Import from YouTube Takeout, NewPipe, FreeTube, OPML and Stream Tube; export everything
- A proxy for all traffic, incognito, a portable mode for USB drives, opening at startup
- English, Tiếng Việt and 14 other languages

**On Android** the app looks like the one on the computer: liquid glass, moving water, the water seek
bar, light around the film, the same themes and the same three levels of performance. It has background
play, picture-in-picture, gestures and downloads. The glass bends what is behind it from Android 13 on;
older phones get a plain see-through version. The menus are in English and Tiếng Việt, and partly in
Russian. To bring your data over from Stream Tube, export a full backup there and restore it in Iruka.

**It tells you what's new.** All three apps let you know when a new version is out, and after an
update they show what it brought. Both are in *Settings → About*, where the notices can be turned off.

<p align="center">
  <img src="docs/screenshots/android-watch.png" alt="Watching on Android" width="230">
  &nbsp;
  <img src="docs/screenshots/android-search.png" alt="Searching on Android" width="230">
  &nbsp;
  <img src="docs/screenshots/android-settings.png" alt="Choosing a look on Android" width="230">
</p>

## Keyboard

| Key | | Key | |
| --- | --- | --- | --- |
| `Space` / `K` | play, pause | `F` | fullscreen |
| `←` `→` | 5 seconds back, on | `T` | theater mode |
| `J` `L` | 10 seconds back, on | `I` | mini player |
| `↑` `↓` | volume | `M` | mute |
| `0`…`9` | jump to 0–90 % | `C` | captions |
| `,` `.` | one frame, while paused | `<` `>` | speed |
| hold `Space` | 2× speed | `Ctrl+T` / `Ctrl+W` | open, close a tab |

## Privacy

Iruka has no telemetry, no analytics and no server of its own. It talks to YouTube, to SponsorBlock,
DeArrow and Return YouTube Dislike when they are on, and to GitHub to look for updates. Sign-ins stay
in your profile folder and go only to YouTube and Google.

Your data is in `~/.local/share/Iruka` on Linux and `%APPDATA%\Iruka` on Windows
(or where `IRUKA_DATA_DIR` says). A `portable.txt` beside the program keeps it in a `Data` folder there.

## Checking a download

Every file is built in public by [this workflow](.github/workflows/release.yml), from the code you see here.
A release lists the SHA-256 of its files in `SHA256SUMS.txt`:

```sh
sha256sum --check --ignore-missing SHA256SUMS.txt
```

With the [GitHub CLI](https://cli.github.com) you can also check where a file was built:

```sh
gh attestation verify Iruka-*-x86_64.AppImage --repo SmolSame/iruka
```

## Building

**Desktop:** Rust 1.92 or newer, and on Linux the packages listed in
[linux.yml](.github/workflows/linux.yml).

```sh
git clone https://github.com/SmolSame/iruka.git
cd iruka
cargo build --release      # target/release/iruka
```

libmpv is loaded when the app starts: on Linux install `libmpv2`, `mpv-libs` or `mpv`; on Windows put
`libmpv-2.dll` from [these builds](https://github.com/shinchiro/mpv-winbuild-cmake/releases) beside `iruka.exe`.

**Android:** JDK 21 and the Android SDK 36.

```sh
cd Android/StreamTube-Android
./gradlew assembleDebug
```

[CONTRIBUTING.md](CONTRIBUTING.md) says how to send a change.

## Good to know

- YouTube sometimes answers *"Sign in to confirm you're not a bot"*. Signing in helps, and so does a newer yt-dlp.
- The Linux packages were tried on Debian 13, Fedora and Ubuntu 24.04. On Ubuntu 22.04 without a graphics card the
  window stayed black; with one it hasn't been tried.
- There is no macOS version.
- Iruka is an independent project, not affiliated with or endorsed by YouTube or Google. Playing
  YouTube outside its own apps, without ads, or downloading from it can be against
  [YouTube's terms](https://www.youtube.com/t/terms); you use it at your own risk. If you can, support
  the people you watch.

## Thanks

To [Avaneesh Inamdar](https://github.com/Avaneesh-Inamdar) and everyone who worked on
[Stream Tube](https://github.com/Avaneesh-Inamdar/Stream-Tube-Desktop/graphs/contributors), which most of this
code comes from. Also to [mpv](https://mpv.io), [FFmpeg](https://ffmpeg.org),
[yt-dlp](https://github.com/yt-dlp/yt-dlp), [GPUI](https://www.gpui.rs),
[NewPipe Extractor](https://github.com/TeamNewPipe/NewPipeExtractor),
SponsorBlock, DeArrow and Return YouTube Dislike. The Android app carries the font
[Inter](https://rsms.me/inter) (SIL Open Font License) and the [Lucide](https://lucide.dev) icons (ISC).

The code is under the [MIT license](LICENSE). Some downloads carry libraries with terms of their own:
the Android app contains NewPipe Extractor (GPL-3.0), and the Windows and AppImage builds contain
mpv and FFmpeg (GPL), so those files as a whole are passed on under the GPL. The films in the pictures are
[Big Buck Bunny](https://peach.blender.org) and other open films by
[Blender Studio](https://studio.blender.org), CC BY.

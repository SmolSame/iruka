<p align="center">
  <img src="assets/logo.png" alt="Iruka" width="112">
</p>

<h1 align="center">Iruka</h1>

<p align="center">
  A YouTube app for Linux, Windows and Android.
</p>

<p align="center">
  <a href="https://github.com/SmolSame/iruka/releases/latest"><b>Download</b></a> ·
  <a href="README.vi.md">Tiếng Việt</a> ·
  <a href="https://github.com/SmolSame/iruka/issues">Report a problem</a>
</p>

<p align="center">
  <img src="docs/screenshots/watch.png" alt="Watching a music video in Iruka" width="820">
</p>

Iruka (イルカ, *dolphin*) is a fork of [Stream Tube](https://github.com/Avaneesh-Inamdar/Stream-Tube-Desktop)
with its own look. Videos play through [mpv](https://mpv.io) and there is no browser engine inside. You can use it
with your YouTube account or without one, and you won't see ads.

It is mostly used and tested on one Linux laptop. Windows and Android work, but expect more bugs there, and please
[report them](https://github.com/SmolSame/iruka/issues).

## Download

Everything is on the [latest release](https://github.com/SmolSame/iruka/releases/latest) page.

| System | File | How |
| --- | --- | --- |
| Windows 10/11 (64-bit) | `Iruka-…-setup.exe` | Run it, no administrator needed |
| Windows, without installing | `Iruka-…-windows-x64.zip` | *Extract all*, then open `iruka.exe` |
| Any Linux (x86_64) | `Iruka-…-x86_64.AppImage` | `chmod +x` it and run it |
| Debian, Ubuntu, Mint | `iruka_…_amd64.deb` | `sudo apt install ./iruka_*_amd64.deb` |
| Fedora, openSUSE | `iruka-….x86_64.rpm` | `sudo dnf install ./iruka-*.x86_64.rpm` |
| Arch and others | `Iruka-…-linux-x86_64.tar.gz` | Install `mpv`, unpack, run `./install.sh` |
| Android 8.0+ | `Iruka-Android-….apk` | Open it on the phone and allow the install |

Windows may warn about an unknown publisher because the installer isn't signed. Choose *More info → Run anyway*,
or [check the file](#checking-a-download) first.

Coming from Stream Tube on a computer? Iruka copies its history, subscriptions and sign-in the first time it starts,
and leaves Stream Tube alone. On Android, export a full backup in Stream Tube and restore it in Iruka.

## What it looks like

<p align="center">
  <img src="docs/screenshots/night.png" alt="A music video in the Deep sea theme, its orange light on the page" width="49%">
  <img src="docs/screenshots/search.png" alt="Search results in the Deep sea theme" width="49%">
</p>

The controls sit under the video so they never cover it, and the seek bar is a line of water that ripples while
something plays. The page picks up colour from the edges of the video. On a computer that light also fills the space
where theater mode and fullscreen would have black bars, and the whole page around a Short.

There are 14 colour themes, plus plain light and dark, or you make your own: choose three colours, Iruka works out the rest, and
you can save the result as a file for a friend. Accent colour, font, corners and the glass can all be changed, and
on Linux Iruka can follow the colours of a [Caelestia](https://github.com/caelestia-dots) desktop. If your computer
gets hot or slow, *Settings → Performance* turns the effects down in one click.

<p align="center">
  <img src="docs/screenshots/look.png" alt="The Appearance page in settings" width="700">
</p>

## What it does

- Search, Shorts, playlists, comments, chapters, captions
- Live streams with chat. For finished ones the chat plays along with the video
- Up to 4K, 0.25× to 4× speed, audio only, picture-in-picture, tabs
- Watch together: open a room, give friends its six-digit code, and everyone sees the same second
- A bell for new videos, with one list where you set for each channel whether you hear about all, some or nothing
- Captions translated into your language when a video has none in it (by Google Translate)
- `Ctrl+K` finds any command, page, setting or theme
- `Ctrl+E` lets you drag the buttons under the video and the sidebar around, hide some, and pin channels
- A sleep timer that fades the sound out
- Skips sponsor reads with [SponsorBlock](https://sponsor.ajay.app). [DeArrow](https://dearrow.ajay.app) titles and
  [Return YouTube Dislike](https://returnyoutubedislike.com) are built in too
- Downloads video, audio, subtitles and transcripts. Above 360p this needs yt-dlp and FFmpeg, which Iruka offers to fetch
- Hides Shorts, comments, watched videos or whole channels
- Blocks keywords by topic: block "kpop" and most BLACKPINK videos go too. You can see the names it found and
  remove the wrong ones
- Imports from YouTube Takeout, NewPipe, FreeTube, OPML and Stream Tube, and exports it all again
- Proxy, incognito, portable mode, start with the computer
- 16 languages on the computer. Android has English and Vietnamese, and some Russian

<p align="center">
  <img src="docs/screenshots/arrange.png" alt="Arranging the buttons under the video with Ctrl+E" width="700">
</p>

<p align="center">
  <img src="docs/screenshots/together.png" alt="Two people watching in one room" width="700">
</p>

In a room everybody's Iruka plays the video itself, so nobody streams their screen and the quality is your own. Whoever
pauses, seeks or picks another video does it for all, unless the host switches that off. The host lets each person in, and
a room holds 25. Watching together is new and hasn't been tried between two homes yet, so please report what goes wrong.
There is no chat in a room, so keep your call open.

Phones and computers can share a room.

On a computer, Iruka can use the YouTube sign-in you already have in Firefox, Floorp, Zen or LibreWolf. With Chrome, Edge or
Brave it opens a window to sign in, which closes by itself afterwards. Home, its tabs and Up next are then the same as on
youtube.com. It doesn't touch the browser until you press the button for it.

On Linux it can also open the YouTube links you click in other apps (*Settings → General*). For links inside the browser
there is a [userscript](userscript/iruka.user.js), for Linux and Windows, and the same settings page walks you through
installing it. In Chrome and Edge you also have to turn on *Allow user scripts* for Violentmonkey.

If you use [Fuka](https://github.com/SmolSame/fuka-music) for music, it pauses when a video starts, and the other way round.

## Android

<p align="center">
  <img src="docs/screenshots/android-watch.png" alt="Watching on Android" width="230">
  &nbsp;
  <img src="docs/screenshots/android-search.png" alt="Searching on Android" width="230">
  &nbsp;
  <img src="docs/screenshots/android-settings.png" alt="The Appearance page on Android" width="230">
</p>

The phone app has the same look, plus background play, picture-in-picture, gestures and downloads. The glass only bends
what's behind it on Android 13 and newer. Older phones get a plain see-through version.

## Keyboard

| Key | | Key | |
| --- | --- | --- | --- |
| `Space` / `K` | play, pause | `F` | fullscreen |
| `←` `→` | 5 seconds back, on | `T` | theater mode |
| `J` `L` | 10 seconds back, on | `I` | mini player |
| `↑` `↓` | volume | `M` | mute |
| `0`…`9` | jump to 0–90 % | `C` | captions |
| `,` `.` | one frame, while paused | `<` `>` | speed |
| hold `Space` | 2× speed | `P` | picture-in-picture |
| `S` | save a picture of the video | `Ctrl+V` | open the YouTube link you copied |
| `Ctrl+T` / `Ctrl+W` | open, close a tab | `Ctrl+Shift+T` | bring back a closed tab |
| `Ctrl+K` | commands | `Ctrl+E` | arrange buttons and sidebar |

`?` shows the rest, and there you can change most of them. The mouse wheel works over the speed button and the seek bar.

## Known problems

- YouTube sometimes answers *"Sign in to confirm you're not a bot"*. Signing in helps, and so does a newer yt-dlp.
- On Ubuntu 22.04 without a graphics card the window stayed black. With one it hasn't been tried. The Linux packages
  did run on Debian 13, Fedora and Ubuntu 24.04.
- Rooms don't work through a proxy, and some networks (schools, offices) may block them.
- There is no macOS version.

## Privacy

Iruka has no telemetry and no server of its own. It talks to YouTube, to GitHub to look for updates (you can turn the
notices off), and to SponsorBlock, DeArrow and Return YouTube Dislike when they are on. If you have captions translated,
their words go to Google Translate. Sign-ins stay in your profile folder and go only to YouTube and Google.

While you are in a room, the computers in it connect to each other, so the people there can see each other's IP address,
name and what is playing. They find each other through the public servers of [iroh](https://www.iroh.computer), which also
pass the data on, encrypted, when two networks can't connect directly. Give the code only to friends. Outside a room none
of this runs.

Your data is in `~/.local/share/Iruka` on Linux and `%APPDATA%\Iruka` on Windows, or wherever `IRUKA_DATA_DIR` points.
Put a `portable.txt` beside the program to keep it in a `Data` folder there.

## Checking a download

[This workflow](.github/workflows/release.yml) builds every file from the code in this repository. Each release has a
`SHA256SUMS.txt`:

```sh
sha256sum --check --ignore-missing SHA256SUMS.txt
```

With the [GitHub CLI](https://cli.github.com) you can also check where a file was built:

```sh
gh attestation verify Iruka-*-x86_64.AppImage --repo SmolSame/iruka
```

## Building

For the desktop app you need Rust 1.92 or newer, and on Linux the packages listed in
[linux.yml](.github/workflows/linux.yml).

```sh
git clone https://github.com/SmolSame/iruka.git
cd iruka
cargo build --release      # target/release/iruka
```

It loads libmpv when it starts. On Linux install `libmpv2`, `mpv-libs` or `mpv`. On Windows put `libmpv-2.dll` from
[these builds](https://github.com/shinchiro/mpv-winbuild-cmake/releases) beside `iruka.exe`.

For Android you need JDK 21 and the Android SDK 36. Watching together also needs the NDK and Rust's Android targets.
Leave out the first line and you get an app without it.

```sh
Android/room/build.sh arm64-v8a
cd Android/StreamTube-Android
./gradlew assembleDebug
```

To send a change, see [CONTRIBUTING.md](CONTRIBUTING.md).

## Credits and licence

Most of this code comes from [Stream Tube](https://github.com/Avaneesh-Inamdar/Stream-Tube-Desktop) by
[Avaneesh Inamdar](https://github.com/Avaneesh-Inamdar) and its
[contributors](https://github.com/Avaneesh-Inamdar/Stream-Tube-Desktop/graphs/contributors). It also relies on
[mpv](https://mpv.io), [FFmpeg](https://ffmpeg.org), [yt-dlp](https://github.com/yt-dlp/yt-dlp),
[GPUI](https://www.gpui.rs), [iroh](https://github.com/n0-computer/iroh), [NewPipe Extractor](https://github.com/TeamNewPipe/NewPipeExtractor), SponsorBlock, DeArrow and
Return YouTube Dislike. The Android app carries the font [Inter](https://rsms.me/inter) (SIL Open Font License) and the
[Lucide](https://lucide.dev) icons (ISC).

The code is under the [MIT license](LICENSE). The Android app contains NewPipe Extractor (GPL-3.0), and the Windows and
AppImage builds contain mpv and FFmpeg (GPL), so those files as a whole are passed on under the GPL.

Iruka is not affiliated with YouTube or Google. Playing YouTube outside its own apps, without ads, or downloading from it can
be against [YouTube's terms](https://www.youtube.com/t/terms), so you use it at your own risk. If you can, support the people
you watch.

The videos in the pictures belong to their makers: *Way 2 U* by [Ouro Kronii](https://www.youtube.com/@OuroKronii), *THIS IS MYTH* by
[hololive English](https://www.youtube.com/@hololiveEnglish) and *Stellar Stellar* by [Hoshimachi Suisei](https://www.youtube.com/@HoshimachiSuisei).
They have nothing to do with Iruka.

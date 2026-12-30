<div align="center">

<a href="https://ayaanrustagi.com/titan/film.mp4"><img src="docs/images/film.webp" width="100%" alt="Titan's film. His eyes open in the dark. He dives into the notch of a MacBook, finds the switch and turns the Mac dark. He asks before he sends a message. Then he becomes the T in TITAN. Say it. He does it."></a>

<sub>An animation, not a screen recording. Click it for the video with sound.</sub>

<br>

<a href="https://github.com/ayaanrustagi/titan/releases/latest/download/Titan.dmg"><img src="docs/images/download.svg" width="300" alt="Download for Mac"></a>

[Website](https://ayaanrustagi.com/titan) · [All releases](https://github.com/ayaanrustagi/titan/releases)

<br>

<img src="docs/images/mac.webp" width="100%" alt="He has his own mouse. A MacBook with System Settings open: Titan's white pointer clicks the dark look, and dark spreads over the screen.">

<img src="docs/images/asks.webp" width="49.4%" alt="He asks first. Titan looks over the question he shows before he types a message to Ann."> <img src="docs/images/looks.webp" width="49.4%" alt="Day and night. Titan's window in white stone and in dark metal.">

<img src="docs/images/eyes.webp" width="100%" alt="Read his eyes. Blue is listening, orange is working, green is done.">

</div>

## Install it on a Mac

You need an Apple Silicon Mac (M1 or later) with macOS 26 or later, and a paid Claude plan such as Pro or Max.
Titan runs on [Claude Code](https://code.claude.com/docs/en/setup). If you don't have it yet, he installs it with you.

1. Download **Titan.dmg** with the link above.
2. Open the file and drag **Titan** onto **Applications**.

   <img src="docs/images/install.webp" width="560" alt="Drag. Done. The window that opens: Titan on the left, an arrow, and the Applications folder on the right.">
3. Open Titan. The first time, macOS says it can't check the app, because it isn't registered with Apple. Choose **Done**,
   open **System Settings > Privacy & Security**, scroll down and choose **Open Anyway**.
4. Titan looks for Claude Code. If it is missing, press **Install**, then **Sign In**.
5. Titan asks for Accessibility, Screen Recording and the microphone. Turn them on, and let it download its speech model
   (about 300 MB).

Every Mac has its own settings and permissions. There are no automatic updates: download the new file to update.

## Good to know

- **Claude only.** It starts your own installed, signed-in `claude` command and uses your Claude plan. It never reads,
  stores or sends your sign-in.
- **It asks first.** Sending, deleting, posting and running things need your yes. You can turn this off in Settings.
- **It types only where it should.** Before every key it checks that the right app is in front, and stops if it isn't.
- **Files.** Settings, memory and speech models are in `~/Library/Application Support/BUADive-Local`.

## Build it

The Rust tools live in `.toolchain`, which is not part of this repository. With Rust 1.99.1 and Xcode installed, run
`scripts/package-mac.sh`. The app and the disk image land in `target/release`. Each Mac that builds makes its own signing
key, so macOS asks for the permissions again when you switch between builds from different Macs.

The website is in `site`, and its 3D scenes are in `site-src`. To rebuild it, run `npm install` and `npm run build` in `site-src`.

The pictures above come from `site-src/pictures`. The windows in them are drawn by Titan itself, with sample tasks.

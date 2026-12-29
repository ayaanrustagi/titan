<div align="center">

<img src="assets/logo.png" width="128" alt="Titan logo: a silver Greek helmet with a glowing blue T">

# Titan

**Tactical Intelligence That Acts Now.** A voice assistant for the Mac that does things on the screen for you.

**[Download Titan for Mac](https://github.com/ayaanrustagi/titan/releases/latest/download/Titan.dmg)**

</div>

## Install it on a Mac

You need an Apple Silicon Mac (M1 or later) with macOS 26 or later, and [Claude Code](https://code.claude.com/docs/en/setup)
installed and signed in with your Claude plan.

1. Sign in to GitHub in the browser, because this repository is private. Then download **Titan.dmg** with the link above.
2. Open the file and drag **Titan** onto **Applications**.
3. Open Titan. The first time, macOS says it can't check the app, because it isn't registered with Apple. Choose **Done**,
   open **System Settings > Privacy & Security**, scroll down and choose **Open Anyway**.
4. Titan asks for Accessibility, Screen Recording and the microphone. Turn them on, and let it download its speech model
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

## Where it comes from

Titan is adapted from [AliSharjeell/BUADive](https://github.com/AliSharjeell/BUADive) 4.0.0. The original has no license,
so this repository and its downloads are for private use only: keep it private. The original's text is in
[docs/original-readme.md](docs/original-readme.md).

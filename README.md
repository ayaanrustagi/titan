<div align="center">

<img src="assets/logo.png" width="128" alt="Titan logo: a silver Greek helmet with a glowing blue T">

# Titan

**Tactical Intelligence That Acts Now.** A voice assistant for the Mac that does things on the screen for you.

<a href="https://github.com/ayaanrustagi/titan/releases/latest/download/Titan.dmg"><img src="docs/images/download.svg" width="300" alt="Download for Mac"></a>

[All releases](https://github.com/ayaanrustagi/titan/releases)

<img src="docs/images/home.jpg" width="820" alt="Titan's main window: the helmet logo on a colored sound wave, with the words What can I do for you?">

</div>

## What it looks like

Titan lives in the notch. It shows what it hears, then what it is doing.

<p>
<img src="docs/images/notch-listening.jpg" width="49%" alt="The notch while you speak, showing the words draw a house with a red">
<img src="docs/images/notch-working.jpg" width="49%" alt="The notch while Titan works, showing the step Drawing the roof and windows">
</p>

It asks before it sends something for you.

<img src="docs/images/approval.jpg" width="560" alt="A question from Titan before it types a message to Ann, with the buttons Allow All Until I Quit, Don't Allow and Allow">

The window shows a task step by step.

<img src="docs/images/task.jpg" width="820" alt="A finished task: open youtube and go to mrbeast, done in 6.4 seconds">

<sub>Drawn by Titan itself with sample tasks.</sub>

## Install it on a Mac

You need an Apple Silicon Mac (M1 or later) with macOS 26 or later, and [Claude Code](https://code.claude.com/docs/en/setup)
installed and signed in with your Claude plan.

1. Download **Titan.dmg** with the link above.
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


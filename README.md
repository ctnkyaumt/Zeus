<p align="center">
  <img src="docs/assets/images/logo.svg" alt="Zeus logo" width="96" height="96">
</p>

<h1 align="center">Zeus</h1>

<p align="center"><strong>WhatsApp, native and fast — tuned for Windows x86_64.</strong><br>A privacy-first, native desktop WhatsApp client built with Rust and egui.</p>

<p align="center">
  <a href="https://github.com/ctnkyaumt/Zeus/releases/latest"><strong>Download</strong></a> ·
  <a href="#whats-different-in-this-fork">What's different</a> ·
  <a href="#install">Install</a> ·
  <a href="#link-your-phone">Link your phone</a> ·
  <a href="#credits">Credits</a>
</p>

<p align="center">
  <img src="https://img.shields.io/badge/Built_with-Rust-24292f" alt="Built with Rust">
  <img src="https://img.shields.io/badge/Windows-x86__64-24292f" alt="Windows x86_64">
  <a href="LICENSE"><img src="https://img.shields.io/badge/License-MIT-24292f" alt="MIT license"></a>
  <a href="https://github.com/ctnkyaumt/Zeus/releases"><img src="https://img.shields.io/github/downloads/ctnkyaumt/Zeus/total?label=Downloads&color=24292f" alt="Total downloads"></a>
</p>

This repository (`ctnkyaumt/Zeus`) is a Windows x86_64–focused fork of
[Zeus](https://github.com/ItIsNotKeshav/Zeus) by
[Keshav](https://github.com/ItIsNotKeshav), originally forked from
[ZapFast](https://github.com/crmne/zapfast) by
[Carmine Paolino](https://github.com/crmne). It is a native WhatsApp app
written in Rust with [egui](https://www.egui.rs), with no browser engine
inside. It links to your phone as a companion device, the way WhatsApp Web
does, and keeps your chats in a SQLCipher-encrypted archive on your own
computer.

<p align="center">
  <img src="docs/readme/chat-dark.png" alt="Zeus in its Dark theme, showing a conversation with a photo, a file, voice messages, a quoted reply, and a link preview">
</p>

<p align="center"><em>The screenshots use made-up demo chats, never real conversations.</em></p>

## What's different in this fork

Built on top of upstream Zeus and ZapFast, this fork focuses on Windows
reliability, privacy-first defaults, and power-user chat organization:

- **Windows x86_64 focus**
  - Dedicated Windows CI and release builds (`x86_64-pc-windows-msvc`), shipping both an Inno Setup installer and a portable `.zip`.
  - Direct Windows Media Foundation camera backend (replacing `nokhwa` on Windows) alongside video-call crash, thread-stack, and stutter hardening.
  - Windows default browser profile launching via `AssocQueryStringW`, preserving `--user-data-dir` and quoted command-line arguments so links open in your chosen browser profile.
  - Windows Desktop and Start Menu shortcut icon syncing whenever you switch the App Icon in Settings.
- **Privacy-first defaults**
  - Per-kind media auto-download toggles (**Photos**, **Videos and GIFs**, **Audio and voice messages**, **Documents**, **Stickers**) — **all OFF by default** until you opt in.
  - **Opt-in link previews** (**Settings > Account > Privacy > Fetch link previews**, OFF by default).
  - **Automatic background update checks and downloads disabled** (no silent GitHub polling or background downloads; update manually from [Releases](https://github.com/ctnkyaumt/Zeus/releases)).
  - **Daily append-only privacy-safe logs** written to `logs/zeus-YYYY-MM-DD.txt` with URLs, JIDs, tokens, and phone numbers scrubbed.
- **Power-user chat organization**
  - Custom categories strip in the chat list with **Settings > Chats > Categories** visibility toggles.
  - Long-press drag-to-order chats inside custom categories (order stays fixed even when new messages arrive).
  - Up to **6 pinned chats** (pins 4–6 stay local so WhatsApp's 3-pin phone limit is never overwritten).
  - Category forwarding and paced forwarding beyond 5 recipients.

## Your look

Nine themes, each in light and dark, with an accent of your own that works on
every one of them. Frosted panels with blur you can switch off, doodle
wallpapers in several styles, and an app icon to match.

<p align="center">
  <img src="docs/readme/chat-light.png" alt="Zeus's Light theme" width="49%">
  <img src="docs/readme/chat-dracula.png" alt="Zeus with the Dracula theme" width="49%">
</p>
<p align="center">
  <img src="docs/readme/chat-catppuccin.png" alt="Zeus with the Catppuccin theme" width="49%">
  <img src="docs/readme/chat-nord.png" alt="Zeus with the Nord theme" width="49%">
</p>
<p align="center">
  <img src="docs/readme/chat-messages.png" alt="Zeus with the Messages look, with its own bubble shapes" width="49%">
  <img src="docs/readme/doodles.png" alt="Zeus in the Light theme with accent-coloured travel doodles" width="49%">
</p>

## Chats that feel good

Frosted composer, attachment previews while files send, reactions you can pick
from the message, and a message menu with Reply, Edit, Forward, Pin and more.

<p align="center">
  <img src="docs/readme/composer.png" alt="Zeus's composer with its attachment and poll menu open" width="49%">
  <img src="docs/readme/reactions.png" alt="Zeus's reaction picker and messages with reactions" width="49%">
</p>

PDFs open in Zeus's own reader, a card that flies out of the message and
keeps your place. Searching a chat opens in a frosted card beside it, and
opt-in link previews show rich details when enabled.

<p align="center">
  <img src="docs/readme/pdf.png" alt="A PDF open in Zeus's built-in reader, in the Catppuccin theme" width="49%">
  <img src="docs/readme/chat-search.png" alt="Searching a chat in Zeus, the results in a frosted card beside the conversation" width="49%">
</p>

## Settings

Your account up front, then Appearance, Chats, Notifications, Calls and
voice, Storage and General, each group of options on its own card. Pick your
microphone and camera (with a live preview), turn on push to talk, configure
per-kind auto-downloads, and choose the app icon.

<p align="center">
  <img src="docs/readme/settings-appearance.png" alt="Zeus Settings, Appearance: a theme previewed on a chat, theme tiles, accents, mode and Glass" width="49%">
  <img src="docs/readme/settings-chats.png" alt="Zeus Settings, Chats, in the Light theme" width="49%">
</p>
<p align="center">
  <img src="docs/readme/settings-notifications.png" alt="Zeus Settings, Notifications, in the Dracula theme" width="49%">
  <img src="docs/readme/settings-camera.png" alt="Zeus Settings, Calls and voice: microphone, camera with a live preview, and push to talk" width="49%">
</p>
<p align="center">
  <img src="docs/readme/settings-app-icon.png" alt="Zeus Settings: the app icon picker with fourteen bolt-Z icons, in the Light theme" width="49%">
</p>

## Install

This fork's CI builds **Windows x86_64** binaries only. Prebuilt macOS and
Linux binaries are not shipped here (see upstream [Zeus](https://github.com/ItIsNotKeshav/Zeus)
or [ZapFast](https://github.com/crmne/zapfast), or build from source).

| Target | How |
|---|---|
| **Windows x86_64 (Installer)** | Download `zeus-v<version>-x86_64-pc-windows-msvc-setup.exe` from [Releases](https://github.com/ctnkyaumt/Zeus/releases/latest). It installs for your user without administrator rights. Automatic updates are disabled, so update manually from Releases. It is not code-signed, so Windows SmartScreen warns once: choose **More info**, then **Run anyway**. |
| **Windows x86_64 (Portable)** | Download `zeus-v<version>-x86_64-pc-windows-msvc.zip` from [Releases](https://github.com/ctnkyaumt/Zeus/releases/latest), extract it, and run `zeus.exe`. Verify checksums against `SHA256SUMS.txt`. |
| **From source** | Install Rust (`1.98` or newer) and `cmake`, then run `cargo build --release --locked`. On Linux, ALSA, PipeWire, and `clang` headers are also required. |

## Link your phone

1. Open Zeus. It shows a QR code.
2. On your phone, open WhatsApp, go to **Linked devices**, and choose **Link a device**.
3. Scan the code. Your recent chats appear, and Zeus asks your phone for older history as you scroll.

Zeus is a companion device, so your phone remains the main account. Your chats
stay in an encrypted archive on this computer, and nothing goes to a server
of ours.

## Guides

New to Zeus? The [user guide](USER-GUIDE.md) covers installing, linking your
phone and everyday use.

Zeus shares ZapFast's core behaviour, so the
[ZapFast guides](https://zapfast.rocks/) also apply: how linking works,
settings and stored files, shortcuts, and making your own theme. Their
screenshots show ZapFast's name and colours.

## Credits

This project stands on the work of two upstream projects:

- **[ZapFast](https://github.com/crmne/zapfast)**, created and maintained by **Carmine Paolino** ([@crmne](https://github.com/crmne), [paolino.me](https://paolino.me)) and its [contributors](https://github.com/crmne/zapfast/graphs/contributors). The app, its design, and the vast majority of its code are their work — please [star and support ZapFast](https://github.com/crmne/zapfast).
- **[Zeus](https://github.com/ItIsNotKeshav/Zeus)**, created and maintained by **Keshav** ([@ItIsNotKeshav](https://github.com/ItIsNotKeshav)).
- **[This fork](https://github.com/ctnkyaumt/Zeus)**, maintained by **ctnkyaumt** ([@ctnkyaumt](https://github.com/ctnkyaumt)).

Zeus also builds on:

- [whatsapp-rust](https://github.com/oxidezap/whatsapp-rust) for the WhatsApp protocol
- [egui](https://www.egui.rs) and [fastframe](https://fastframe.dev) for the interface and desktop integration
- the open-source libraries listed in [THIRD-PARTY-NOTICES.md](THIRD-PARTY-NOTICES.md)

## Disclaimer

Zeus is an unofficial client. It is not affiliated with, endorsed by, or
connected to WhatsApp or Meta. Use it at your own risk: WhatsApp can limit
accounts that use unofficial clients.

## License

MIT. Copyright (c) 2026 Carmine Paolino, Keshav, and ctnkyaumt. See [LICENSE](LICENSE).

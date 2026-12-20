<div align="center">

<img src="tauri/ui/public/assets/images/icon/icon.png" alt="MetalDaze Launcher" width="100"/>

# MetalDaze Launcher

**Official MetalDaze Estudio launcher for Minecraft Java Edition**

[![Status](https://img.shields.io/badge/status-in%20development-yellow?style=flat-square)](https://github.com/GhanxocS/MetalDaze-Launcher/releases)
[![Version](https://img.shields.io/github/v/release/GhanxocS/MetalDaze-Launcher?label=version&style=flat-square)](https://github.com/GhanxocS/MetalDaze-Launcher/releases/latest)
[![Platform](https://img.shields.io/badge/platform-Windows%2010%2F11-0078D6?style=flat-square&logo=windows)](https://github.com/GhanxocS/MetalDaze-Launcher/releases/latest)
[![Tauri](https://img.shields.io/badge/Tauri-24C8D8?style=flat-square&logo=tauri&logoColor=white)](https://tauri.app/)
[![Rust](https://img.shields.io/badge/Rust-000000?style=flat-square&logo=rust&logoColor=white)](https://www.rust-lang.org/)
[![License](https://img.shields.io/badge/license-Luuxis%20License%20v1.0-lightgrey?style=flat-square)](./LICENSE.md)

<br/>

[![Discord](https://img.shields.io/badge/Discord-5865F2?style=for-the-badge&logo=discord&logoColor=white)](https://discord.gg/TS8ukADASe)
[![YouTube](https://img.shields.io/badge/YouTube-FF0000?style=for-the-badge&logo=youtube&logoColor=white)](https://www.youtube.com/@MetalDazeEstudio)

</div>

---

## 📸 Preview

<img width="1914" height="1028" alt="MetalDaze Launcher Screenshot" src="https://github.com/user-attachments/assets/8ae758ea-4233-4b65-92b5-767350773274" />

---

## What is MetalDaze Launcher?

MetalDaze Launcher is the official launcher for **MetalDaze Estudio**, designed to make playing on our community servers and modpacks simple: sign in with your Microsoft account, pick an instance, and the launcher takes care of the rest (Java, mods, configuration, and updates).

Since **version 3.0**, the launcher has been rebuilt on **[Tauri](https://tauri.app/)** with a **Rust** core:

- 🪶 **Much lighter** — the installer drops from ~110 MB to **~4 MB**.
- 🛡️ **More secure** — the UI has no direct access to your system, and updates are signed: the launcher rejects any update that doesn't come from MetalDaze Estudio.
- 🔄 **Zero data loss** — if you already had the launcher, it updates automatically and preserves your accounts, instances, worlds, and settings.

---

## Features

- 🔐 **Microsoft Login** — official authentication for premium Minecraft accounts; sessions persist across restarts
- 🎮 **Instances & modpacks** — Forge, NeoForge, Fabric, Quilt, and vanilla, with multiple instances in the same launcher
- 📦 **Smart sync** — downloads only what's missing, verifies every file, and cleans up leftovers without touching your worlds or settings
- ☕ **Automatic Java** — downloads and uses the exact Java version required by each Minecraft version
- 🧭 **Discover** — browse and install available instances
- 📰 **News** — server updates delivered directly inside the launcher
- 🎨 **Skins & capes** — 3D viewer, local skin history, and cape switching
- 🖼️ **Media** — gallery with screenshots for each instance
- 🛠️ **Per-instance tools** — verify files, launch in safe mode (default game options), quick launch, view included mods, open folder, and crash doctor
- ⏹️ **Cancel downloads** — stop at any time; already downloaded files are reused next time
- ⏱️ **Playtime tracking** per instance
- ⚙️ **Full settings** — RAM, Java, resolution, video & audio, theme and accent color, storage
- 🌐 **Spanish & English**
- 🎵 **Discord Rich Presence** — displays your activity on Discord while you play
- ☁️ **Cloud-hosted mods** — files are served from the Modrinth CDN and Cloudflare R2, with automatic retries on connection failures

---

## Download

> Download the **latest version** from **[Releases](https://github.com/GhanxocS/MetalDaze-Launcher/releases/latest)**: the file `MetalDaze.Launcher_X.Y.Z_x64-setup.exe` (~4 MB).

- **Requirements:** 64-bit Windows 10 or 11.
- **Already have the launcher?** No need to download anything: on launch it automatically updates to the new version, keeping your accounts and instances intact, and uninstalls the old launcher automatically.
- **Windows warning:** the installer is not yet signed with a code-signing certificate, so Windows may show *"Windows protected your PC"*. Click **More info → Run anyway**.

The `MetalDaze-Launcher-win*.exe` and `latest.yml` files in the releases are only used to update legacy launchers (version 2.x or older); you do not need to download them.

---

## Tech Stack

<div align="center">

![Tauri](https://img.shields.io/badge/Tauri-24C8D8?style=for-the-badge&logo=tauri&logoColor=white)
![Rust](https://img.shields.io/badge/Rust-000000?style=for-the-badge&logo=rust&logoColor=white)
![JavaScript](https://img.shields.io/badge/JavaScript-F7DF1E?style=for-the-badge&logo=javascript&logoColor=black)
![HTML5](https://img.shields.io/badge/HTML5-E34F26?style=for-the-badge&logo=html5&logoColor=white)
![CSS3](https://img.shields.io/badge/CSS3-1572B6?style=for-the-badge&logo=css3&logoColor=white)
![Vite](https://img.shields.io/badge/Vite-646CFF?style=for-the-badge&logo=vite&logoColor=white)
![Express](https://img.shields.io/badge/Express-000000?style=for-the-badge&logo=express&logoColor=white)
![Cloudflare](https://img.shields.io/badge/Cloudflare%20R2-F38020?style=for-the-badge&logo=cloudflare&logoColor=white)

</div>

- **[Tauri v2](https://tauri.app/)** + **Rust** — desktop launcher foundation (WebView2 UI)
- **[portablemc](https://github.com/mindstorm38/portablemc)** — Minecraft and mod loader installation and launching
- **[skinview3d](https://github.com/bs-community/skinview3d)** — 3D skin viewer
- **[Express](https://expressjs.com/)** — custom backend for configuration, news, and instances
- **[Cloudflare R2](https://www.cloudflare.com/developer-platform/r2/)** — storage and distribution for instance files

---

## For Developers

| Folder | Contents |
|---|---|
| [`tauri/`](./tauri) | Current launcher: UI in `tauri/ui`, Rust core in `tauri/src-tauri` |
| [`src/`](./src) | Previous Electron launcher, now bridge version 2.9.0 that migrates players to the new launcher |
| [`docs/`](./docs) | UI-to-Rust contract, baseline tests, and release guide |
| [`tools/`](./tools) | Release and testing scripts |

Requirements: [Rust](https://rustup.rs/) (MSVC toolchain), [Node.js](https://nodejs.org/), and WebView2 (included in Windows 11).

```bash
cd tauri
npm install
npx tauri dev
```

In development mode, the launcher uses the `tauri/data` folder instead of your real data. To publish a release, see [`docs/publicar.md`](./docs/publicar.md).

---

## Credits

This project was originally based on **[Selvania Launcher](https://github.com/luuxis/Selvania-Launcher)** by **[Luuxis](https://github.com/luuxis)**.

Thanks to Luuxis for building a solid, well-structured, open-source foundation that made this project possible, and for **[minecraft-java-core](https://github.com/luuxis/minecraft-java-core)**, which powered earlier versions of the launcher.

| | |
|---|---|
| 📦 Original repository | [Selvania Launcher](https://github.com/luuxis/Selvania-Launcher) |
| 👤 Luuxis on GitHub | [github.com/luuxis](https://github.com/luuxis) |
| 📄 License | [Luuxis License v1.0](./LICENSE.md) |

Thanks also to the authors of [portablemc](https://github.com/mindstorm38/portablemc) (Apache-2.0), [Tauri](https://tauri.app/), and [skinview3d](https://github.com/bs-community/skinview3d).

---

<div align="center">

Developed with dedication by **MetalDaze Estudio**

[![Discord](https://img.shields.io/badge/Join%20our%20Discord-5865F2?style=for-the-badge&logo=discord&logoColor=white)](https://discord.gg/TS8ukADASe)
[![YouTube](https://img.shields.io/badge/Follow%20us%20on%20YouTube-FF0000?style=for-the-badge&logo=youtube&logoColor=white)](https://www.youtube.com/@MetalDazeEstudio)

</div>

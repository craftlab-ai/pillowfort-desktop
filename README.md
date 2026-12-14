<div align="center">

<img src="docs/assets/craftlab-mark.svg" alt="CraftLab AI" width="52" height="52" />

# Pillowfort Desktop

**AI-native 2D/3D Game Studio built in Rust + Tauri v2 — create playable games from prompts, draw edits directly on top of the live game canvas, hot-swap revisions in the background, remix, and export standalone ZIP packages. Powered by your Antigravity subscription (`agy` CLI — zero API key) or optional BYOK.**

**English** · [**Português (BR)**](README.pt-BR.md)

[![Landing Page](https://img.shields.io/badge/Landing_Page-CraftLab_AI-C8F542?style=for-the-badge&labelColor=121316)](https://craftlab-ai.github.io/pillowfort-desktop/)
[![Release](https://img.shields.io/github/v/release/craftlab-ai/pillowfort-desktop?style=for-the-badge&color=F6F7F2&labelColor=121316)](https://github.com/craftlab-ai/pillowfort-desktop/releases/latest)
[![CI](https://img.shields.io/github/actions/workflow/status/craftlab-ai/pillowfort-desktop/ci.yml?branch=main&style=for-the-badge&label=CI&labelColor=121316)](https://github.com/craftlab-ai/pillowfort-desktop/actions/workflows/ci.yml)
[![License: MIT](https://img.shields.io/badge/License-MIT-A1A7B3?style=for-the-badge&labelColor=121316)](LICENSE)

[**⬇ Download Latest Release (`.msi` / `.exe` / `.dmg` / `.AppImage`)**](https://github.com/craftlab-ai/pillowfort-desktop/releases/latest) · [**🌐 Landing Page**](https://craftlab-ai.github.io/pillowfort-desktop/) · [**▶ HD Demo Video (MP4)**](https://craftlab-ai.github.io/pillowfort-desktop/assets/pillowfort-demo.mp4)

<br />

<img src="docs/assets/pillowfort-demo.gif" alt="Pillowfort Desktop Live Game Creation Demo" width="860" />

</div>

---

## Why Pillowfort Desktop?

Inspired by Google Labs Pillowfort and engineered for local-first desktop speed in **Rust**, **Pillowfort Desktop** turns natural-language ideas and visual sketches into playable 2D/3D HTML5/Canvas/WebGL games right on your machine:

- **Antigravity Subscription Built-In (`agy` CLI — Default):** Generate and iterate games using your existing **Antigravity** subscription with **zero API key setup**. Optional BYOK support is also included for **Google Gemini**, **OpenAI**, and **Anthropic**.
- **In-Canvas Visual Editing:** Switch from `▶ Play` to `✏️ Edit (In-Canvas)` at any time. Draw freehand strokes, circles, rectangles, arrows, or drop numbered **Comment Pins (`📍`)** directly over the live game — Pillowfort composites the screenshot + annotations in Rust (`pf-canvas`) and sends the visual context straight to the AI.
- **Non-Blocking Background Hot-Swap:** Keep playing `v1` while the AI generates `v2` in the background. When ready, apply the new revision with one click or roll back to any version on the **Timeline**.
- **Procedural Assets Engine (`pf-assets`):** Deterministic pixel-art sprite generator (`Character`, `Enemy`, `Coin`, `Tile`, `Projectile`) + pure-Rust 44.1 kHz retro WAV SFX synthesizer (`Jump`, `Coin`, `Explosion`, `Laser`, `Powerup`, `Hit`).
- **One-Click Remix & Standalone ZIP Export:** Fork any project or template (`Neon Bounce`, `Prism Tunnel 3D`, or your own creations) and export a self-contained playable `.zip` bundle (`pf-exporter`).
- **Sandboxed Local Runtime (`game://`):** Games execute inside an isolated iframe served via a custom Rust protocol with strict path traversal protection and runtime error capture for automatic **Auto-Fix**.

---

## Live Studio Tour (Real Run)

| Studio & Antigravity Integration | Prompt-to-Game Creation (`Cyber Dash Craft`) |
| :---: | :---: |
| <img src="docs/assets/shot-settings.png" alt="Antigravity Subscription Config" width="420" /> | <img src="docs/assets/shot-new-game.png" alt="New Game AI Modal" width="420" /> |
| **In-Canvas Visual Editing** | **Live Gameplay, Versions & ZIP Export** |
| <img src="docs/assets/shot-in-canvas.png" alt="In-Canvas Visual Editing" width="420" /> | <img src="docs/assets/shot-gameplay.png" alt="Generated Game Live Gameplay" width="420" /> |

---

## Modular Rust Architecture

Pillowfort Desktop is structured as a clean, testable Cargo workspace (14 unit tests + strict `clippy -D warnings` CI):

```text
pillowfort-desktop/
├── apps/
│   └── desktop/          # Tauri v2 desktop shell, IPC commands & Studio UI
├── crates/
│   ├── pf-core/          # Domain models (Project, Revision, AiConfig, Annotations)
│   ├── pf-storage/       # SQLite metadata + atomic revision filesystem & path sanitization
│   ├── pf-ai/            # Antigravity CLI (agy --print) + Gemini / OpenAI / Anthropic BYOK
│   ├── pf-canvas/        # In-Canvas screenshot + vector annotation compositor
│   ├── pf-assets/        # Procedural pixel-art sprites & retro WAV SFX synthesizer
│   ├── pf-runtime/       # Sandboxed game:// protocol + JS error capture
│   └── pf-exporter/      # Standalone playable ZIP packager
├── docs/                 # CraftLab AI Landing Page (GitHub Pages)
└── .github/workflows/    # Cross-platform CI & Tauri Release Installers
```

---

## Quick Start

### Option 1 — Download Native Installer
Download the latest prebuilt binary for **Windows (`.msi` / `.exe`)**, **macOS (`.dmg`)**, or **Linux (`.AppImage` / `.deb`)** from [**GitHub Releases**](https://github.com/craftlab-ai/pillowfort-desktop/releases/latest).

### Option 2 — Build from Source (Rust)

```bash
git clone https://github.com/craftlab-ai/pillowfort-desktop.git
cd pillowfort-desktop

# Run workspace tests & clippy
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings

# Launch Pillowfort Desktop
cargo run -p pillowfort-desktop
```

### AI Provider Setup
1. **Antigravity Subscription (Default — Zero API Key):** Make sure `agy` CLI is installed and signed in (`agy login`). Pillowfort Desktop detects `agy` automatically on startup.
2. **BYOK (Optional):** Open **⚙️ Configurar IA** in the sidebar and select **Google Gemini**, **OpenAI**, or **Anthropic** with your own API key.

---

## Part of CraftLab AI

Built with Rust by [**CraftLab AI**](https://github.com/craftlab-ai). Licensed under the [MIT License](LICENSE).

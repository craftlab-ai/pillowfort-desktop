# Contributing to Pillowfort Desktop

Thank you for helping improve **Pillowfort Desktop** — an open-source CraftLab AI project built in Rust + Tauri v2.

## Prerequisites

- **Rust** (stable toolchain, 1.80+)
- **Windows:** WebView2 Runtime (pre-installed on Windows 10/11) + Visual Studio Build Tools
- **Linux:** `libwebkit2gtk-4.1-dev`, `libappindicator3-dev`, `librsvg2-dev`, `patchelf`, `libssl-dev`
- **macOS:** Xcode Command Line Tools

## Development Workflow

```bash
# Run all workspace unit tests
cargo test --workspace

# Run strict clippy checks (CI requires zero warnings)
cargo clippy --workspace --all-targets -- -D warnings

# Run the desktop studio in debug mode
cargo run -p pillowfort-desktop
```

## Workspace Layout

| Crate | Responsibility |
| --- | --- |
| `crates/pf-core` | Domain models (`Project`, `Revision`, `AiConfig`, `Annotation`, `JobStatus`) |
| `crates/pf-storage` | Local SQLite metadata + atomic revision storage & path sanitization |
| `crates/pf-ai` | Antigravity CLI (`agy --print`) subscription engine + BYOK providers (Gemini, OpenAI, Anthropic) |
| `crates/pf-canvas` | In-Canvas visual editing composite (screenshot + annotations + pins) |
| `crates/pf-assets` | Procedural pixel-art sprite generator & 44.1 kHz retro WAV SFX synthesizer |
| `crates/pf-runtime` | Sandboxed `game://` custom protocol & console error capture |
| `crates/pf-exporter` | Standalone playable `.zip` bundle exporter |
| `apps/desktop` | Tauri v2 desktop shell and studio UI |

## Pull Request Checklist

1. Keep PRs focused on a single feature or bug fix.
2. Add or update unit tests in the affected crate.
3. Ensure `cargo test --workspace` and `cargo clippy --workspace --all-targets -- -D warnings` pass cleanly.
4. Use conventional commit prefixes (`feat:`, `fix:`, `docs:`, `chore:`).

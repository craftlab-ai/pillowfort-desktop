# Security Policy

## Supported Versions

| Version | Supported |
| --- | :---: |
| `0.1.x` | ✅ |

## Security Architecture

- **Sandboxed Game Runtime:** Generated games run inside an isolated iframe served via a custom `game://` protocol with strict path sanitization (`pf-storage::sanitize_rel_path` blocks `..`, empty, and root-escape paths).
- **Local-First Credentials:** API keys (optional BYOK) are stored locally in the user's OS application data directory and never sent to CraftLab servers. When using the default **Antigravity (`agy` CLI)** provider, no API key is stored at all.
- **No Telemetry:** Pillowfort Desktop does not collect analytics, usage logs, or prompts.

## Reporting a Vulnerability

If you discover a security issue (such as a path traversal, sandbox escape, or command injection), please report it privately via **GitHub Security Advisories** at:

`https://github.com/craftlab-ai/pillowfort-desktop/security/advisories/new`

Please do not open a public issue for undisclosed vulnerabilities.

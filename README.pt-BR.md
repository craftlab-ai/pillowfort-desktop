<div align="center">

<img src="docs/assets/craftlab-mark.svg" alt="CraftLab AI" width="52" height="52" />

# Pillowfort Desktop

**Estúdio de Criação de Jogos 2D/3D com IA em Rust + Tauri v2 — crie jogos jogáveis a partir de prompts, desenhe edições diretamente sobre a tela do jogo, aplique novas versões em segundo plano (hot-swap), faça remix e exporte pacotes ZIP autônomos. Integrado à sua assinatura Antigravity (`agy` CLI — sem API Key) ou BYOK opcional.**

[**English**](README.md) · **Português (BR)**

[![Landing Page](https://img.shields.io/badge/Landing_Page-CraftLab_AI-C8F542?style=for-the-badge&labelColor=121316)](https://craftlab-ai.github.io/pillowfort-desktop/?lang=pt)
[![Release](https://img.shields.io/github/v/release/craftlab-ai/pillowfort-desktop?style=for-the-badge&color=F6F7F2&labelColor=121316)](https://github.com/craftlab-ai/pillowfort-desktop/releases/latest)
[![CI](https://img.shields.io/github/actions/workflow/status/craftlab-ai/pillowfort-desktop/ci.yml?branch=main&style=for-the-badge&label=CI&labelColor=121316)](https://github.com/craftlab-ai/pillowfort-desktop/actions/workflows/ci.yml)
[![Licença: MIT](https://img.shields.io/badge/Licen%C3%A7a-MIT-A1A7B3?style=for-the-badge&labelColor=121316)](LICENSE)

[**⬇ Baixar Última Release (`.msi` / `.exe` / `.dmg` / `.AppImage`)**](https://github.com/craftlab-ai/pillowfort-desktop/releases/latest) · [**🌐 Landing Page**](https://craftlab-ai.github.io/pillowfort-desktop/?lang=pt) · [**▶ Vídeo Demo em HD (MP4)**](https://craftlab-ai.github.io/pillowfort-desktop/assets/pillowfort-demo.mp4)

<br />

<img src="docs/assets/pillowfort-demo.gif" alt="Demonstração ao vivo do Pillowfort Desktop criando um jogo" width="860" />

</div>

---

## Por que o Pillowfort Desktop?

Inspirado no Google Labs Pillowfort e construído em **Rust** com arquitetura local-first, o **Pillowfort Desktop** transforma ideias em linguagem natural e rascunhos visuais em jogos 2D/3D jogáveis direto no seu computador:

- **Assinatura Antigravity Integrada (`agy` CLI — Padrão):** Crie e evolua jogos usando sua assinatura **Antigravity** sem precisar gerar ou pagar chaves de API externas. Também inclui suporte opcional BYOK para **Google Gemini**, **OpenAI** e **Anthropic**.
- **Edição Visual In-Canvas:** Alterne entre `▶ Play` e `✏️ Edit (In-Canvas)` a qualquer momento. Desenhe traços livres, círculos, retângulos, setas ou fixe **Pins numerados (`📍`)** diretamente sobre o jogo — o motor em Rust (`pf-canvas`) compõe o screenshot com as anotações e envia tudo para a IA.
- **Hot-Swap em Segundo Plano:** Continue jogando a versão `v1` enquanto a IA gera a `v2` em background. Quando ficar pronta, aplique com um clique ou volte para qualquer revisão na **Timeline de Versões**.
- **Motor Procedural de Assets (`pf-assets`):** Gerador determinístico de sprites pixel-art (`Character`, `Enemy`, `Coin`, `Tile`, `Projectile`) + sintetizador retrô WAV 44.1 kHz em Rust puro (`Jump`, `Coin`, `Explosion`, `Laser`, `Powerup`, `Hit`).
- **Remix Instantâneo e Exportação ZIP:** Faça fork de qualquer projeto ou template (`Neon Bounce`, `Prism Tunnel 3D` ou suas criações) e exporte um arquivo `.zip` jogável em qualquer navegador (`pf-exporter`).
- **Runtime Local Isolado (`game://`):** Os jogos rodam em iframe sandbox servido via protocolo customizado em Rust com sanitização rígida contra path traversal e captura de erros JS para **Auto-Fix**.

---

## Tour Real do Estúdio

| Assinatura Antigravity Integrada | Criação de Jogo por Prompt (`Cyber Dash Craft`) |
| :---: | :---: |
| <img src="docs/assets/shot-settings.png" alt="Configuração Antigravity CLI" width="420" /> | <img src="docs/assets/shot-new-game.png" alt="Modal Novo Jogo com IA" width="420" /> |
| **Edição Visual In-Canvas** | **Gameplay ao Vivo, Versões e Exportação ZIP** |
| <img src="docs/assets/shot-in-canvas.png" alt="Edição Visual In-Canvas" width="420" /> | <img src="docs/assets/shot-gameplay.png" alt="Gameplay do Jogo Gerado" width="420" /> |

---

## Arquitetura Modular em Rust

Workspace Cargo limpo, modular e testado (14 testes unitários + CI com `clippy -D warnings`):

- `apps/desktop` — Shell nativo Tauri v2, comandos IPC e interface do Estúdio.
- `crates/pf-core` — Modelos de domínio (`Project`, `Revision`, `AiConfig`, `Annotation`).
- `crates/pf-storage` — Metadados SQLite + armazenamento atômico de revisões e sanitização de caminhos.
- `crates/pf-ai` — Provedor Antigravity (`agy --print`) + Gemini / OpenAI / Anthropic BYOK.
- `crates/pf-canvas` — Compositor de screenshots + anotações vetoriais In-Canvas.
- `crates/pf-assets` — Sprites pixel-art procedurais e sintetizador de efeitos sonoros WAV retrô.
- `crates/pf-runtime` — Protocolo isolado `game://` + captura de erros em runtime.
- `crates/pf-exporter` — Empacotador ZIP autônomo.

---

## Como Rodar

### Opção 1 — Baixar Instalador Nativo
Baixe o executável/instalador pronto para **Windows (`.msi` / `.exe`)**, **macOS (`.dmg`)** ou **Linux (`.AppImage` / `.deb`)** em [**GitHub Releases**](https://github.com/craftlab-ai/pillowfort-desktop/releases/latest).

### Opção 2 — Compilar do Código-Fonte

```bash
git clone https://github.com/craftlab-ai/pillowfort-desktop.git
cd pillowfort-desktop

cargo test --workspace
cargo run -p pillowfort-desktop
```

---

## Parte do Ecossistema CraftLab AI

Desenvolvido em Rust pela [**CraftLab AI**](https://github.com/craftlab-ai). Licenciado sob [MIT](LICENSE).

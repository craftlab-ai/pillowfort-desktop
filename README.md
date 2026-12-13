# Pillowfort Desktop (Rust)

Estúdio desktop nativo em **Rust + Tauri v2** inspirado no **Google Labs Pillowfort** para criar, editar visualmente (*In-Canvas Editing*), remixar e exportar jogos 2D e 3D com IA.

## Recursos Principais

- **In-Canvas Visual Editing:** pause o jogo instantaneamente (`Play / Edit`), desenhe círculos, setas ou rabiscos livres e fixe **Pins numerados (`#1`, `#2`)** diretamente sobre o frame congelado. O crate `pf-canvas` (Rust + `tiny-skia`) compõe as anotações sobre o screenshot e envia para a IA multimodal.
- **Processamento em Background + Hot-Swap:** continue jogando enquanto a IA gera uma nova revisão em staging (`tokio`), com aplicação em 1 clique e histórico completo de **Undo / Rollback**.
- **Criação Flexível:** prompt livre, modo guiado (2D/3D, gênero, mecânica, estilo visual, controles) e upload de rascunhos/imagens de referência.
- **Provedor de IA Configurável (BYOK):** suporte nativo para **Google Gemini**, **OpenAI** e **Anthropic**.
- **Galeria de Templates & Remix:** inclui jogos demo jogáveis offline (**Neon Bounce 2D** e **Prism Tunnel 3D**) com clonagem instantânea.
- **Auto-Fix de Erros de Runtime:** captura exceções do jogo via `window.__PF_BRIDGE__` e permite correção em 1 clique.
- **Exportação ZIP:** empacota o jogo ativo em um `.zip` autocontido.

## Arquitetura do Workspace Cargo

```text
pillowfort-rs/
├── crates/
│   ├── pf-core/       # Modelos de domínio (Project, Revision, StrokeShape, CanvasPin, AiConfig)
│   ├── pf-storage/    # Persistência local SQLite + versionamento de revisões e remix
│   ├── pf-canvas/     # Compositing de frame PNG + traços vetoriais e pins (tiny-skia + image)
│   ├── pf-ai/         # Cliente multimodal (Gemini / OpenAI / Anthropic) + Auto-Fix
│   ├── pf-runtime/    # Injeção da ponte __PF_BRIDGE__ (Play/Pause, Frame Capture, Telemetry)
│   └── pf-exporter/   # Empacotamento ZIP autocontido
└── apps/
    └── desktop/       # App desktop Tauri v2 + Studio UI + templates 2D/3D
```

## Como Executar

Pré-requisitos: **Rust 1.80+** (`cargo`) e WebView2 (já incluso no Windows 10/11).

```bash
# Rodar testes das crates Rust
cargo test --workspace

# Compilar e abrir o app desktop
cargo run -p pillowfort-desktop
```

## Licença

MIT

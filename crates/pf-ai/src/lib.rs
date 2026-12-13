use pf_canvas::{composite_annotations, strip_data_url_prefix};
use pf_core::{
    AiConfig, AiProviderKind, CoreError, CoreResult, GameFile, GuidedCreationInput,
    InCanvasEditPayload,
};
use reqwest::Client;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AiGameOutput {
    pub summary: String,
    pub files: Vec<GameFile>,
}

const SYSTEM_PROMPT: &str = r#"You are Pillowfort Desktop AI, an expert 2D and 3D browser game engineer.
You build complete, immediately playable, polished HTML5 games (Canvas 2D or Three.js/WebGL + procedural WebAudio SFX) inside a local desktop sandbox.

RULES:
1. Always output valid JSON matching this exact schema (no markdown fences outside JSON):
   {
     "summary": "Short description of what was created or changed (in the user's language)",
     "files": [
       { "path": "index.html", "content": "..." },
       { "path": "game.js", "content": "..." },
       { "path": "style.css", "content": "..." }
     ]
   }
2. The entry point MUST be `index.html`. Keep the game self-contained with zero external network fetches (no CDN links unless strictly necessary; prefer pure Canvas 2D / custom WebGL or inline shaders/procedural textures and WebAudio API).
3. Ensure the main `<canvas>` fills 100% of the viewport (`100vw x 100vh`, `display:block`, `overflow:hidden`, `margin:0`).
4. Respect `window.__PF_BRIDGE__` automatically injected by the desktop runtime (standard `requestAnimationFrame` and `AudioContext` work out of the box with Play/Pause and frame capture).
5. When editing an existing game, preserve working mechanics and return the updated files cleanly.
6. When an annotated screenshot with strokes and numbered pins (#1, #2, ...) is provided, inspect the visual marks carefully and fix/apply every requested visual or gameplay change at those exact screen areas."#;

pub struct AiClient {
    http: Client,
}

impl Default for AiClient {
    fn default() -> Self {
        Self::new()
    }
}

impl AiClient {
    pub fn new() -> Self {
        Self {
            http: Client::new(),
        }
    }

    pub async fn generate_new_game(
        &self,
        config: &AiConfig,
        input: &GuidedCreationInput,
    ) -> CoreResult<AiGameOutput> {
        let user_prompt = format!(
            "Create a brand-new playable {:?} game.\n\
             Title: {}\n\
             Concept: {}\n\
             Genre: {}\n\
             Visual Style: {}\n\
             Core Mechanic: {}\n\
             Controls: {}\n\
             Make it fun, responsive, visually crisp, with score/HUD, restart flow, and procedural WebAudio SFX.",
            input.dimension,
            input.title,
            input.concept,
            input.genre,
            input.visual_style,
            input.core_mechanic,
            input.controls,
        );

        let image_b64 = input
            .sketch_png_base64
            .as_deref()
            .map(|s| strip_data_url_prefix(s).to_string());

        self.call_model(config, &user_prompt, image_b64.as_deref())
            .await
    }

    pub async fn apply_in_canvas_edit(
        &self,
        config: &AiConfig,
        payload: &InCanvasEditPayload,
        current_files: &[GameFile],
    ) -> CoreResult<AiGameOutput> {
        let annotated_png_b64 = if !payload.frame_png_base64.is_empty() {
            Some(composite_annotations(
                &payload.frame_png_base64,
                &payload.strokes,
                &payload.pins,
            )?)
        } else {
            None
        };

        let mut prompt = String::new();
        prompt.push_str("Apply the following In-Canvas visual edits and instructions to the existing game.\n\n");

        if !payload.global_prompt.trim().is_empty() {
            prompt.push_str("USER REQUEST:\n");
            prompt.push_str(&payload.global_prompt);
            prompt.push_str("\n\n");
        }

        if !payload.pins.is_empty() {
            prompt.push_str("PINNED COMMENTS ON SCREEN (normalized 0..1 coordinates from top-left):\n");
            for pin in &payload.pins {
                prompt.push_str(&format!(
                    "- Pin #{} at (x={:.2}, y={:.2}): {}\n",
                    pin.number, pin.position.x, pin.position.y, pin.comment
                ));
            }
            prompt.push('\n');
        }

        if !payload.runtime_errors.is_empty() {
            prompt.push_str("RUNTIME CONSOLE ERRORS DETECTED:\n");
            for err in &payload.runtime_errors {
                prompt.push_str(&format!("- {}\n", err));
            }
            prompt.push('\n');
        }

        prompt.push_str("CURRENT GAME FILES:\n");
        for f in current_files {
            prompt.push_str(&format!("--- FILE: {} ---\n{}\n\n", f.path, f.content));
        }

        self.call_model(config, &prompt, annotated_png_b64.as_deref())
            .await
    }

    pub async fn autofix_runtime_errors(
        &self,
        config: &AiConfig,
        errors: &[String],
        current_files: &[GameFile],
    ) -> CoreResult<AiGameOutput> {
        let mut prompt = String::from("Fix all runtime errors in this game while preserving gameplay and visuals.\n\nERRORS:\n");
        for e in errors {
            prompt.push_str(&format!("- {}\n", e));
        }
        prompt.push_str("\nCURRENT FILES:\n");
        for f in current_files {
            prompt.push_str(&format!("--- FILE: {} ---\n{}\n\n", f.path, f.content));
        }
        self.call_model(config, &prompt, None).await
    }

    async fn call_model(
        &self,
        config: &AiConfig,
        user_prompt: &str,
        image_png_b64: Option<&str>,
    ) -> CoreResult<AiGameOutput> {
        if config.api_key.trim().is_empty() {
            return Err(CoreError::AiProvider(
                "API key não configurada. Abra Configurações (⚙️) e informe sua chave Gemini, OpenAI ou Anthropic.".into(),
            ));
        }

        let raw_text = match config.provider {
            AiProviderKind::Gemini => self.call_gemini(config, user_prompt, image_png_b64).await?,
            AiProviderKind::OpenAi => self.call_openai(config, user_prompt, image_png_b64).await?,
            AiProviderKind::Anthropic => {
                self.call_anthropic(config, user_prompt, image_png_b64)
                    .await?
            }
        };

        parse_game_output(&raw_text)
    }

    async fn call_gemini(
        &self,
        config: &AiConfig,
        user_prompt: &str,
        image_png_b64: Option<&str>,
    ) -> CoreResult<String> {
        let model = if config.model.trim().is_empty() {
            "gemini-2.5-flash"
        } else {
            config.model.trim()
        };
        let base = config
            .base_url
            .as_deref()
            .filter(|s| !s.trim().is_empty())
            .unwrap_or("https://generativelanguage.googleapis.com");

        let url = format!(
            "{}/v1beta/models/{}:generateContent?key={}",
            base.trim_end_matches('/'),
            model,
            config.api_key.trim()
        );

        let mut parts = vec![json!({ "text": user_prompt })];
        if let Some(b64) = image_png_b64 {
            parts.push(json!({
                "inline_data": {
                    "mime_type": "image/png",
                    "data": b64
                }
            }));
        }

        let body = json!({
            "system_instruction": {
                "parts": [{ "text": SYSTEM_PROMPT }]
            },
            "contents": [{
                "role": "user",
                "parts": parts
            }],
            "generationConfig": {
                "responseMimeType": "application/json",
                "temperature": 0.4
            }
        });

        let resp = self
            .http
            .post(&url)
            .json(&body)
            .send()
            .await
            .map_err(|e| CoreError::AiProvider(format!("Gemini request failed: {}", e)))?;

        let status = resp.status();
        let val: Value = resp
            .json()
            .await
            .map_err(|e| CoreError::AiProvider(format!("Gemini response parse failed: {}", e)))?;

        if !status.is_success() {
            return Err(CoreError::AiProvider(format!(
                "Gemini HTTP {}: {}",
                status, val
            )));
        }

        val["candidates"][0]["content"]["parts"][0]["text"]
            .as_str()
            .map(|s| s.to_string())
            .ok_or_else(|| CoreError::AiProvider(format!("Empty Gemini output: {}", val)))
    }

    async fn call_openai(
        &self,
        config: &AiConfig,
        user_prompt: &str,
        image_png_b64: Option<&str>,
    ) -> CoreResult<String> {
        let model = if config.model.trim().is_empty() {
            "gpt-4o"
        } else {
            config.model.trim()
        };
        let base = config
            .base_url
            .as_deref()
            .filter(|s| !s.trim().is_empty())
            .unwrap_or("https://api.openai.com/v1");
        let url = format!("{}/chat/completions", base.trim_end_matches('/'));

        let mut content = vec![json!({ "type": "text", "text": user_prompt })];
        if let Some(b64) = image_png_b64 {
            content.push(json!({
                "type": "image_url",
                "image_url": {
                    "url": format!("data:image/png;base64,{}", b64)
                }
            }));
        }

        let body = json!({
            "model": model,
            "response_format": { "type": "json_object" },
            "messages": [
                { "role": "system", "content": SYSTEM_PROMPT },
                { "role": "user", "content": content }
            ]
        });

        let resp = self
            .http
            .post(&url)
            .bearer_auth(config.api_key.trim())
            .json(&body)
            .send()
            .await
            .map_err(|e| CoreError::AiProvider(format!("OpenAI request failed: {}", e)))?;

        let status = resp.status();
        let val: Value = resp
            .json()
            .await
            .map_err(|e| CoreError::AiProvider(format!("OpenAI parse failed: {}", e)))?;

        if !status.is_success() {
            return Err(CoreError::AiProvider(format!(
                "OpenAI HTTP {}: {}",
                status, val
            )));
        }

        val["choices"][0]["message"]["content"]
            .as_str()
            .map(|s| s.to_string())
            .ok_or_else(|| CoreError::AiProvider(format!("Empty OpenAI output: {}", val)))
    }

    async fn call_anthropic(
        &self,
        config: &AiConfig,
        user_prompt: &str,
        image_png_b64: Option<&str>,
    ) -> CoreResult<String> {
        let model = if config.model.trim().is_empty() {
            "claude-sonnet-4-20250514"
        } else {
            config.model.trim()
        };
        let base = config
            .base_url
            .as_deref()
            .filter(|s| !s.trim().is_empty())
            .unwrap_or("https://api.anthropic.com/v1");
        let url = format!("{}/messages", base.trim_end_matches('/'));

        let mut content = Vec::new();
        if let Some(b64) = image_png_b64 {
            content.push(json!({
                "type": "image",
                "source": {
                    "type": "base64",
                    "media_type": "image/png",
                    "data": b64
                }
            }));
        }
        content.push(json!({ "type": "text", "text": user_prompt }));

        let body = json!({
            "model": model,
            "max_tokens": 8192,
            "system": SYSTEM_PROMPT,
            "messages": [{ "role": "user", "content": content }]
        });

        let resp = self
            .http
            .post(&url)
            .header("x-api-key", config.api_key.trim())
            .header("anthropic-version", "2023-06-01")
            .json(&body)
            .send()
            .await
            .map_err(|e| CoreError::AiProvider(format!("Anthropic request failed: {}", e)))?;

        let status = resp.status();
        let val: Value = resp
            .json()
            .await
            .map_err(|e| CoreError::AiProvider(format!("Anthropic parse failed: {}", e)))?;

        if !status.is_success() {
            return Err(CoreError::AiProvider(format!(
                "Anthropic HTTP {}: {}",
                status, val
            )));
        }

        val["content"][0]["text"]
            .as_str()
            .map(|s| s.to_string())
            .ok_or_else(|| CoreError::AiProvider(format!("Empty Anthropic output: {}", val)))
    }
}

pub fn parse_game_output(raw: &str) -> CoreResult<AiGameOutput> {
    let trimmed = raw.trim();
    let json_slice = if let Some(start) = trimmed.find('{') {
        if let Some(end) = trimmed.rfind('}') {
            &trimmed[start..=end]
        } else {
            trimmed
        }
    } else {
        trimmed
    };

    let output: AiGameOutput = serde_json::from_str(json_slice).map_err(|e| {
        CoreError::AiProvider(format!(
            "Model returned invalid JSON structure: {}. Raw prefix: {}",
            e,
            &trimmed.chars().take(240).collect::<String>()
        ))
    })?;

    if output.files.is_empty() {
        return Err(CoreError::AiProvider(
            "Model returned zero game files".into(),
        ));
    }

    Ok(output)
}

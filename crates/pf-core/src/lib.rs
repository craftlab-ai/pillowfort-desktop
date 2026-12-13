use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use thiserror::Error;
use uuid::Uuid;

#[derive(Debug, Error)]
pub enum CoreError {
    #[error("project not found: {0}")]
    ProjectNotFound(String),
    #[error("revision not found: {0}")]
    RevisionNotFound(String),
    #[error("invalid path: {0}")]
    InvalidPath(String),
    #[error("storage error: {0}")]
    Storage(String),
    #[error("ai provider error: {0}")]
    AiProvider(String),
    #[error("canvas compositing error: {0}")]
    Canvas(String),
    #[error("export error: {0}")]
    Export(String),
}

pub type CoreResult<T> = Result<T, CoreError>;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Project {
    pub id: String,
    pub name: String,
    pub description: String,
    pub dimension: GameDimension,
    pub active_revision_id: String,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum GameDimension {
    #[serde(rename = "2d")]
    TwoD,
    #[serde(rename = "3d")]
    ThreeD,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Revision {
    pub id: String,
    pub project_id: String,
    pub parent_revision_id: Option<String>,
    pub number: u32,
    pub summary: String,
    pub status: RevisionStatus,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum RevisionStatus {
    Ready,
    Staging,
    Failed,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GameFile {
    pub path: String,
    pub content: String,
}

/// Ponto normalizado (0.0..=1.0) sobre o viewport do jogo
#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct NormPoint {
    pub x: f32,
    pub y: f32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum StrokeShape {
    Freehand {
        points: Vec<NormPoint>,
        color: String,
        width: f32,
    },
    Circle {
        center: NormPoint,
        radius_x: f32,
        radius_y: f32,
        color: String,
        width: f32,
    },
    Rect {
        origin: NormPoint,
        width: f32,
        height: f32,
        color: String,
        width_px: f32,
    },
    Arrow {
        from: NormPoint,
        to: NormPoint,
        color: String,
        width: f32,
    },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CanvasPin {
    pub number: u32,
    pub position: NormPoint,
    pub comment: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InCanvasEditPayload {
    pub project_id: String,
    pub base_revision_id: String,
    /// Frame capturado do canvas em base64 PNG (sem ou com prefixo data:image/png;base64,)
    pub frame_png_base64: String,
    pub strokes: Vec<StrokeShape>,
    pub pins: Vec<CanvasPin>,
    pub global_prompt: String,
    pub runtime_errors: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GuidedCreationInput {
    pub title: String,
    pub concept: String,
    pub genre: String,
    pub dimension: GameDimension,
    pub visual_style: String,
    pub core_mechanic: String,
    pub controls: String,
    pub sketch_png_base64: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum AiProviderKind {
    Antigravity,
    Gemini,
    OpenAi,
    Anthropic,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AiConfig {
    pub provider: AiProviderKind,
    pub api_key: String,
    pub model: String,
    pub base_url: Option<String>,
}

impl Default for AiConfig {
    fn default() -> Self {
        Self {
            provider: AiProviderKind::Antigravity,
            api_key: String::new(),
            model: String::new(),
            base_url: None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TemplateMeta {
    pub id: String,
    pub name: String,
    pub description: String,
    pub dimension: GameDimension,
    pub accent_color: String,
    pub tags: Vec<String>,
}

pub fn new_id() -> String {
    Uuid::new_v4().to_string()
}

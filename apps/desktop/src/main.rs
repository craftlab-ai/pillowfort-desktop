#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod templates;

use pf_ai::{check_antigravity_cli, AiClient, AntigravityStatus};
use pf_assets::{
    generate_pixel_sprite, synthesize_sfx, GeneratedAsset, SfxPreset, SpriteSpec,
};
use pf_core::{
    AiConfig, GameFile, GuidedCreationInput, InCanvasEditPayload, Project, Revision, TemplateMeta,
};
use pf_exporter::export_revision_to_zip;
use pf_runtime::{guess_mime, inject_bridge_into_html};
use pf_storage::Storage;
use serde::Serialize;
use std::path::PathBuf;
use std::sync::Arc;
use tauri::{AppHandle, Emitter, Manager, State};

struct AppState {
    storage: Arc<Storage>,
    ai: Arc<AiClient>,
}

#[derive(Debug, Clone, Serialize)]
struct JobEvent {
    job_id: String,
    project_id: String,
    status: String,
    message: String,
    revision: Option<Revision>,
}

#[tauri::command]
fn list_templates() -> Vec<TemplateMeta> {
    templates::list_templates()
}

#[tauri::command]
fn list_projects(state: State<AppState>) -> Result<Vec<Project>, String> {
    state.storage.list_projects().map_err(|e| e.to_string())
}

#[tauri::command]
fn create_from_template(
    state: State<AppState>,
    template_id: String,
    custom_name: Option<String>,
) -> Result<(Project, Revision), String> {
    let (meta, files) = templates::template_files(&template_id)
        .ok_or_else(|| format!("Template não encontrado: {}", template_id))?;
    let name = custom_name.filter(|s| !s.trim().is_empty()).unwrap_or(meta.name);
    state
        .storage
        .create_project(
            name,
            meta.description,
            meta.dimension,
            &files,
            format!("Criado a partir do template {}", template_id),
        )
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn remix_project(
    state: State<AppState>,
    project_id: String,
    new_name: String,
) -> Result<(Project, Revision), String> {
    state
        .storage
        .remix_project(&project_id, new_name)
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn delete_project(state: State<AppState>, project_id: String) -> Result<(), String> {
    state
        .storage
        .delete_project(&project_id)
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn list_revisions(state: State<AppState>, project_id: String) -> Result<Vec<Revision>, String> {
    state
        .storage
        .list_revisions(&project_id)
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn set_active_revision(
    state: State<AppState>,
    project_id: String,
    revision_id: String,
) -> Result<Project, String> {
    state
        .storage
        .set_active_revision(&project_id, &revision_id)
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn read_revision_files(
    state: State<AppState>,
    project_id: String,
    revision_id: String,
) -> Result<Vec<GameFile>, String> {
    state
        .storage
        .read_revision_files(&project_id, &revision_id)
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn save_ai_config(state: State<AppState>, config: AiConfig) -> Result<(), String> {
    state
        .storage
        .save_ai_config(&config)
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn load_ai_config(state: State<AppState>) -> Result<AiConfig, String> {
    let cfg = state
        .storage
        .load_ai_config()
        .map_err(|e| e.to_string())?
        .unwrap_or_default();
    Ok(cfg)
}

#[tauri::command]
async fn check_antigravity_status(custom_path: Option<String>) -> AntigravityStatus {
    check_antigravity_cli(custom_path.as_deref()).await
}

#[tauri::command]
async fn create_game_with_ai(
    state: State<'_, AppState>,
    input: GuidedCreationInput,
) -> Result<(Project, Revision), String> {
    let config = state
        .storage
        .load_ai_config()
        .map_err(|e| e.to_string())?
        .unwrap_or_default();

    let generated = state
        .ai
        .generate_new_game(&config, &input)
        .await
        .map_err(|e| e.to_string())?;

    state
        .storage
        .create_project(
            input.title,
            input.concept,
            input.dimension,
            &generated.files,
            generated.summary,
        )
        .map_err(|e| e.to_string())
}

/// Dispara uma edição In-Canvas em background (não bloqueia o usuário enquanto joga).
/// Emite eventos `pf:job_update` quando inicia, conclui ou falha.
#[tauri::command]
fn submit_in_canvas_edit(
    app: AppHandle,
    state: State<AppState>,
    payload: InCanvasEditPayload,
) -> Result<String, String> {
    let config = state
        .storage
        .load_ai_config()
        .map_err(|e| e.to_string())?
        .unwrap_or_default();

    let job_id = pf_core::new_id();
    let job_id_ret = job_id.clone();
    let project_id = payload.project_id.clone();
    let storage = Arc::clone(&state.storage);
    let ai = Arc::clone(&state.ai);

    let _ = app.emit(
        "pf:job_update",
        JobEvent {
            job_id: job_id.clone(),
            project_id: project_id.clone(),
            status: "running".into(),
            message: "Processando anotações In-Canvas em segundo plano...".into(),
            revision: None,
        },
    );

    tauri::async_runtime::spawn(async move {
        let result: Result<Revision, String> = async {
            let current_files = storage
                .read_revision_files(&payload.project_id, &payload.base_revision_id)
                .map_err(|e| e.to_string())?;

            let output = ai
                .apply_in_canvas_edit(&config, &payload, &current_files)
                .await
                .map_err(|e| e.to_string())?;

            storage
                .create_revision(
                    &payload.project_id,
                    Some(payload.base_revision_id.clone()),
                    output.summary,
                    &output.files,
                    false, // Staging pronto para Hot-Swap quando o usuário quiser
                )
                .map_err(|e| e.to_string())
        }
        .await;

        match result {
            Ok(rev) => {
                let _ = app.emit(
                    "pf:job_update",
                    JobEvent {
                        job_id,
                        project_id,
                        status: "ready".into(),
                        message: format!("Revisão #{} pronta para aplicar!", rev.number),
                        revision: Some(rev),
                    },
                );
            }
            Err(err) => {
                let _ = app.emit(
                    "pf:job_update",
                    JobEvent {
                        job_id,
                        project_id,
                        status: "failed".into(),
                        message: err,
                        revision: None,
                    },
                );
            }
        }
    });

    Ok(job_id_ret)
}

#[tauri::command]
async fn autofix_runtime_errors(
    state: State<'_, AppState>,
    project_id: String,
    base_revision_id: String,
    errors: Vec<String>,
) -> Result<Revision, String> {
    let config = state
        .storage
        .load_ai_config()
        .map_err(|e| e.to_string())?
        .unwrap_or_default();

    let current_files = state
        .storage
        .read_revision_files(&project_id, &base_revision_id)
        .map_err(|e| e.to_string())?;

    let output = state
        .ai
        .autofix_runtime_errors(&config, &errors, &current_files)
        .await
        .map_err(|e| e.to_string())?;

    state
        .storage
        .create_revision(
            &project_id,
            Some(base_revision_id),
            format!("Auto-Fix: {}", output.summary),
            &output.files,
            true,
        )
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn export_project_zip(
    app: AppHandle,
    state: State<AppState>,
    project_id: String,
) -> Result<String, String> {
    let project = state
        .storage
        .get_project(&project_id)
        .map_err(|e| e.to_string())?;
    let rev_dir = state
        .storage
        .revision_dir(&project.id, &project.active_revision_id);

    let exports_dir = app
        .path()
        .download_dir()
        .unwrap_or_else(|_| PathBuf::from("."))
        .join("pillowfort-exports");

    let safe_name: String = project
        .name
        .chars()
        .map(|c| if c.is_alphanumeric() { c } else { '_' })
        .collect();
    let zip_path = exports_dir.join(format!("{}.zip", safe_name));

    let count = export_revision_to_zip(&rev_dir, &zip_path).map_err(|e| e.to_string())?;
    Ok(format!("{} ({} arquivos)", zip_path.display(), count))
}

#[tauri::command]
fn generate_sprite_asset(spec: SpriteSpec) -> Result<GeneratedAsset, String> {
    generate_pixel_sprite(&spec).map_err(|e| e.to_string())
}

#[tauri::command]
fn generate_sfx_asset(preset: SfxPreset, seed: u64) -> Result<GeneratedAsset, String> {
    synthesize_sfx(preset, seed).map_err(|e| e.to_string())
}

fn main() {
    tracing_subscriber::fmt::init();

    tauri::Builder::default()
        .setup(|app| {
            let data_dir = app
                .path()
                .app_data_dir()
                .unwrap_or_else(|_| PathBuf::from("./pillowfort-data"));
            let storage = Arc::new(
                Storage::open(data_dir).expect("failed to initialize local Pillowfort storage"),
            );

            // Seed inicial com o template Neon Bounce se o usuário ainda não tiver projetos
            if storage.list_projects().map(|p| p.is_empty()).unwrap_or(false) {
                if let Some((meta, files)) = templates::template_files("neon-bounce-2d") {
                    let _ = storage.create_project(
                        meta.name,
                        meta.description,
                        meta.dimension,
                        &files,
                        "Projeto demo inicial".into(),
                    );
                }
            }

            app.manage(AppState {
                storage,
                ai: Arc::new(AiClient::new()),
            });
            Ok(())
        })
        .register_uri_scheme_protocol("game", |ctx, request| {
            let app = ctx.app_handle();
            let state = app.state::<AppState>();

            // URL esperada: game://localhost/<project_id>/<revision_id>/<rel_path>
            let uri_path = request.uri().path().trim_start_matches('/');
            let mut parts = uri_path.splitn(3, '/');
            let project_id = parts.next().unwrap_or("");
            let revision_id = parts.next().unwrap_or("");
            let rel_path = match parts.next() {
                Some("") | None => "index.html",
                Some(p) => p,
            };

            match state
                .storage
                .read_revision_asset_bytes(project_id, revision_id, rel_path)
            {
                Ok(bytes) => {
                    let mime = guess_mime(rel_path);
                    let body = if rel_path.ends_with(".html") || rel_path.ends_with(".htm") {
                        let html = String::from_utf8_lossy(&bytes);
                        inject_bridge_into_html(&html).into_bytes()
                    } else {
                        bytes
                    };
                    tauri::http::Response::builder()
                        .status(200)
                        .header("Content-Type", mime)
                        .header("Cache-Control", "no-store")
                        .body(body)
                        .unwrap()
                }
                Err(err) => tauri::http::Response::builder()
                    .status(404)
                    .header("Content-Type", "text/plain; charset=utf-8")
                    .body(format!("Asset not found: {}", err).into_bytes())
                    .unwrap(),
            }
        })
        .invoke_handler(tauri::generate_handler![
            list_templates,
            list_projects,
            create_from_template,
            remix_project,
            delete_project,
            list_revisions,
            set_active_revision,
            read_revision_files,
            save_ai_config,
            load_ai_config,
            check_antigravity_status,
            create_game_with_ai,
            submit_in_canvas_edit,
            autofix_runtime_errors,
            export_project_zip,
            generate_sprite_asset,
            generate_sfx_asset,
        ])
        .run(tauri::generate_context!())
        .expect("error while running Pillowfort Desktop");
}

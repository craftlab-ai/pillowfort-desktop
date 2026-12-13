use chrono::{DateTime, Utc};
use pf_core::{
    new_id, AiConfig, CoreError, CoreResult, GameDimension, GameFile, Project, Revision,
    RevisionStatus,
};
use rusqlite::{params, Connection, OptionalExtension};
use std::fs;
use std::path::{Component, Path, PathBuf};
use std::sync::Mutex;
use walkdir::WalkDir;

pub struct Storage {
    root_dir: PathBuf,
    conn: Mutex<Connection>,
}

impl Storage {
    pub fn open(root_dir: impl AsRef<Path>) -> CoreResult<Self> {
        let root_dir = root_dir.as_ref().to_path_buf();
        fs::create_dir_all(&root_dir).map_err(|e| CoreError::Storage(e.to_string()))?;

        let db_path = root_dir.join("pillowfort.db");
        let conn = Connection::open(db_path).map_err(|e| CoreError::Storage(e.to_string()))?;

        conn.execute_batch(
            "
            PRAGMA journal_mode = WAL;
            PRAGMA foreign_keys = ON;

            CREATE TABLE IF NOT EXISTS projects (
                id TEXT PRIMARY KEY,
                name TEXT NOT NULL,
                description TEXT NOT NULL,
                dimension TEXT NOT NULL,
                active_revision_id TEXT NOT NULL,
                created_at TEXT NOT NULL,
                updated_at TEXT NOT NULL
            );

            CREATE TABLE IF NOT EXISTS revisions (
                id TEXT PRIMARY KEY,
                project_id TEXT NOT NULL,
                parent_revision_id TEXT,
                number INTEGER NOT NULL,
                summary TEXT NOT NULL,
                status TEXT NOT NULL,
                created_at TEXT NOT NULL,
                FOREIGN KEY (project_id) REFERENCES projects(id) ON DELETE CASCADE
            );

            CREATE TABLE IF NOT EXISTS kv_settings (
                key TEXT PRIMARY KEY,
                value TEXT NOT NULL
            );
            ",
        )
        .map_err(|e| CoreError::Storage(e.to_string()))?;

        Ok(Self {
            root_dir,
            conn: Mutex::new(conn),
        })
    }

    pub fn revision_dir(&self, project_id: &str, revision_id: &str) -> PathBuf {
        self.root_dir
            .join("projects")
            .join(project_id)
            .join("revisions")
            .join(revision_id)
    }

    pub fn create_project(
        &self,
        name: String,
        description: String,
        dimension: GameDimension,
        initial_files: &[GameFile],
        initial_summary: String,
    ) -> CoreResult<(Project, Revision)> {
        let now = Utc::now();
        let project_id = new_id();
        let revision_id = new_id();

        let rev_dir = self.revision_dir(&project_id, &revision_id);
        fs::create_dir_all(&rev_dir).map_err(|e| CoreError::Storage(e.to_string()))?;
        write_files_to_dir(&rev_dir, initial_files)?;

        let project = Project {
            id: project_id.clone(),
            name,
            description,
            dimension,
            active_revision_id: revision_id.clone(),
            created_at: now,
            updated_at: now,
        };

        let revision = Revision {
            id: revision_id.clone(),
            project_id: project_id.clone(),
            parent_revision_id: None,
            number: 1,
            summary: initial_summary,
            status: RevisionStatus::Ready,
            created_at: now,
        };

        let conn = self.conn.lock().map_err(|e| CoreError::Storage(e.to_string()))?;
        conn.execute(
            "INSERT INTO projects (id, name, description, dimension, active_revision_id, created_at, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            params![
                project.id,
                project.name,
                project.description,
                dimension_to_str(project.dimension),
                project.active_revision_id,
                project.created_at.to_rfc3339(),
                project.updated_at.to_rfc3339(),
            ],
        )
        .map_err(|e| CoreError::Storage(e.to_string()))?;

        conn.execute(
            "INSERT INTO revisions (id, project_id, parent_revision_id, number, summary, status, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            params![
                revision.id,
                revision.project_id,
                revision.parent_revision_id,
                revision.number,
                revision.summary,
                status_to_str(revision.status),
                revision.created_at.to_rfc3339(),
            ],
        )
        .map_err(|e| CoreError::Storage(e.to_string()))?;

        Ok((project, revision))
    }

    pub fn list_projects(&self) -> CoreResult<Vec<Project>> {
        let conn = self.conn.lock().map_err(|e| CoreError::Storage(e.to_string()))?;
        let mut stmt = conn
            .prepare(
                "SELECT id, name, description, dimension, active_revision_id, created_at, updated_at
                 FROM projects ORDER BY updated_at DESC",
            )
            .map_err(|e| CoreError::Storage(e.to_string()))?;

        let rows = stmt
            .query_map([], |row| {
                Ok(Project {
                    id: row.get(0)?,
                    name: row.get(1)?,
                    description: row.get(2)?,
                    dimension: str_to_dimension(&row.get::<_, String>(3)?),
                    active_revision_id: row.get(4)?,
                    created_at: parse_dt(&row.get::<_, String>(5)?),
                    updated_at: parse_dt(&row.get::<_, String>(6)?),
                })
            })
            .map_err(|e| CoreError::Storage(e.to_string()))?;

        let mut projects = Vec::new();
        for row in rows {
            projects.push(row.map_err(|e| CoreError::Storage(e.to_string()))?);
        }
        Ok(projects)
    }

    pub fn get_project(&self, project_id: &str) -> CoreResult<Project> {
        let conn = self.conn.lock().map_err(|e| CoreError::Storage(e.to_string()))?;
        conn.query_row(
            "SELECT id, name, description, dimension, active_revision_id, created_at, updated_at
             FROM projects WHERE id = ?1",
            params![project_id],
            |row| {
                Ok(Project {
                    id: row.get(0)?,
                    name: row.get(1)?,
                    description: row.get(2)?,
                    dimension: str_to_dimension(&row.get::<_, String>(3)?),
                    active_revision_id: row.get(4)?,
                    created_at: parse_dt(&row.get::<_, String>(5)?),
                    updated_at: parse_dt(&row.get::<_, String>(6)?),
                })
            },
        )
        .optional()
        .map_err(|e| CoreError::Storage(e.to_string()))?
        .ok_or_else(|| CoreError::ProjectNotFound(project_id.to_string()))
    }

    pub fn delete_project(&self, project_id: &str) -> CoreResult<()> {
        let conn = self.conn.lock().map_err(|e| CoreError::Storage(e.to_string()))?;
        conn.execute("DELETE FROM projects WHERE id = ?1", params![project_id])
            .map_err(|e| CoreError::Storage(e.to_string()))?;
        let dir = self.root_dir.join("projects").join(project_id);
        if dir.exists() {
            let _ = fs::remove_dir_all(dir);
        }
        Ok(())
    }

    pub fn list_revisions(&self, project_id: &str) -> CoreResult<Vec<Revision>> {
        let conn = self.conn.lock().map_err(|e| CoreError::Storage(e.to_string()))?;
        let mut stmt = conn
            .prepare(
                "SELECT id, project_id, parent_revision_id, number, summary, status, created_at
                 FROM revisions WHERE project_id = ?1 ORDER BY number DESC",
            )
            .map_err(|e| CoreError::Storage(e.to_string()))?;

        let rows = stmt
            .query_map(params![project_id], |row| {
                Ok(Revision {
                    id: row.get(0)?,
                    project_id: row.get(1)?,
                    parent_revision_id: row.get(2)?,
                    number: row.get(3)?,
                    summary: row.get(4)?,
                    status: str_to_status(&row.get::<_, String>(5)?),
                    created_at: parse_dt(&row.get::<_, String>(6)?),
                })
            })
            .map_err(|e| CoreError::Storage(e.to_string()))?;

        let mut list = Vec::new();
        for r in rows {
            list.push(r.map_err(|e| CoreError::Storage(e.to_string()))?);
        }
        Ok(list)
    }

    pub fn create_revision(
        &self,
        project_id: &str,
        parent_revision_id: Option<String>,
        summary: String,
        files: &[GameFile],
        activate: bool,
    ) -> CoreResult<Revision> {
        let now = Utc::now();
        let revision_id = new_id();

        let next_num: u32 = {
            let conn = self.conn.lock().map_err(|e| CoreError::Storage(e.to_string()))?;
            let max_num: Option<u32> = conn
                .query_row(
                    "SELECT MAX(number) FROM revisions WHERE project_id = ?1",
                    params![project_id],
                    |r| r.get(0),
                )
                .map_err(|e| CoreError::Storage(e.to_string()))?;
            max_num.unwrap_or(0) + 1
        };

        let rev_dir = self.revision_dir(project_id, &revision_id);
        fs::create_dir_all(&rev_dir).map_err(|e| CoreError::Storage(e.to_string()))?;

        // Se existir parent, copia arquivos base antes de aplicar os novos
        if let Some(ref parent_id) = parent_revision_id {
            let parent_files = self.read_revision_files(project_id, parent_id)?;
            write_files_to_dir(&rev_dir, &parent_files)?;
        }
        write_files_to_dir(&rev_dir, files)?;

        let revision = Revision {
            id: revision_id.clone(),
            project_id: project_id.to_string(),
            parent_revision_id,
            number: next_num,
            summary,
            status: RevisionStatus::Ready,
            created_at: now,
        };

        let conn = self.conn.lock().map_err(|e| CoreError::Storage(e.to_string()))?;
        conn.execute(
            "INSERT INTO revisions (id, project_id, parent_revision_id, number, summary, status, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            params![
                revision.id,
                revision.project_id,
                revision.parent_revision_id,
                revision.number,
                revision.summary,
                status_to_str(revision.status),
                revision.created_at.to_rfc3339(),
            ],
        )
        .map_err(|e| CoreError::Storage(e.to_string()))?;

        if activate {
            conn.execute(
                "UPDATE projects SET active_revision_id = ?1, updated_at = ?2 WHERE id = ?3",
                params![revision.id, now.to_rfc3339(), project_id],
            )
            .map_err(|e| CoreError::Storage(e.to_string()))?;
        }

        Ok(revision)
    }

    pub fn set_active_revision(&self, project_id: &str, revision_id: &str) -> CoreResult<Project> {
        let now = Utc::now();
        {
            let conn = self.conn.lock().map_err(|e| CoreError::Storage(e.to_string()))?;
            let exists: bool = conn
                .query_row(
                    "SELECT EXISTS(SELECT 1 FROM revisions WHERE id = ?1 AND project_id = ?2)",
                    params![revision_id, project_id],
                    |r| r.get(0),
                )
                .map_err(|e| CoreError::Storage(e.to_string()))?;
            if !exists {
                return Err(CoreError::RevisionNotFound(revision_id.to_string()));
            }
            conn.execute(
                "UPDATE projects SET active_revision_id = ?1, updated_at = ?2 WHERE id = ?3",
                params![revision_id, now.to_rfc3339(), project_id],
            )
            .map_err(|e| CoreError::Storage(e.to_string()))?;
        }
        self.get_project(project_id)
    }

    pub fn read_revision_files(
        &self,
        project_id: &str,
        revision_id: &str,
    ) -> CoreResult<Vec<GameFile>> {
        let rev_dir = self.revision_dir(project_id, revision_id);
        if !rev_dir.exists() {
            return Err(CoreError::RevisionNotFound(revision_id.to_string()));
        }

        let mut files = Vec::new();
        for entry in WalkDir::new(&rev_dir).into_iter().filter_map(|e| e.ok()) {
            if entry.file_type().is_file() {
                let rel = entry
                    .path()
                    .strip_prefix(&rev_dir)
                    .map_err(|e| CoreError::Storage(e.to_string()))?;
                let rel_str = rel.to_string_lossy().replace('\\', "/");
                if let Ok(content) = fs::read_to_string(entry.path()) {
                    files.push(GameFile {
                        path: rel_str,
                        content,
                    });
                }
            }
        }
        files.sort_by(|a, b| a.path.cmp(&b.path));
        Ok(files)
    }

    pub fn read_revision_asset_bytes(
        &self,
        project_id: &str,
        revision_id: &str,
        rel_path: &str,
    ) -> CoreResult<Vec<u8>> {
        let safe = sanitize_rel_path(rel_path)?;
        let full = self.revision_dir(project_id, revision_id).join(safe);
        fs::read(&full).map_err(|e| CoreError::Storage(format!("{}: {}", rel_path, e)))
    }

    pub fn remix_project(&self, source_project_id: &str, new_name: String) -> CoreResult<(Project, Revision)> {
        let source = self.get_project(source_project_id)?;
        let files = self.read_revision_files(&source.id, &source.active_revision_id)?;
        self.create_project(
            new_name,
            format!("Remix de {}", source.name),
            source.dimension,
            &files,
            format!("Remix inicial de {}", source.name),
        )
    }

    pub fn save_ai_config(&self, config: &AiConfig) -> CoreResult<()> {
        let json = serde_json::to_string(config).map_err(|e| CoreError::Storage(e.to_string()))?;
        let conn = self.conn.lock().map_err(|e| CoreError::Storage(e.to_string()))?;
        conn.execute(
            "INSERT INTO kv_settings (key, value) VALUES ('ai_config', ?1)
             ON CONFLICT(key) DO UPDATE SET value = excluded.value",
            params![json],
        )
        .map_err(|e| CoreError::Storage(e.to_string()))?;
        Ok(())
    }

    pub fn load_ai_config(&self) -> CoreResult<Option<AiConfig>> {
        let conn = self.conn.lock().map_err(|e| CoreError::Storage(e.to_string()))?;
        let raw: Option<String> = conn
            .query_row(
                "SELECT value FROM kv_settings WHERE key = 'ai_config'",
                [],
                |r| r.get(0),
            )
            .optional()
            .map_err(|e| CoreError::Storage(e.to_string()))?;
        match raw {
            Some(s) => {
                let cfg = serde_json::from_str(&s)
                    .map_err(|e| CoreError::Storage(e.to_string()))?;
                Ok(Some(cfg))
            }
            None => Ok(None),
        }
    }
}

pub fn sanitize_rel_path(rel_path: &str) -> CoreResult<PathBuf> {
    let trimmed = rel_path.trim_start_matches('/').trim_start_matches('\\');
    let mut clean = PathBuf::new();
    for comp in Path::new(trimmed).components() {
        match comp {
            Component::Normal(seg) => clean.push(seg),
            Component::CurDir => {}
            _ => return Err(CoreError::InvalidPath(rel_path.to_string())),
        }
    }
    if clean.as_os_str().is_empty() {
        return Err(CoreError::InvalidPath(rel_path.to_string()));
    }
    Ok(clean)
}

fn write_files_to_dir(dir: &Path, files: &[GameFile]) -> CoreResult<()> {
    for f in files {
        let safe = sanitize_rel_path(&f.path)?;
        let full = dir.join(safe);
        if let Some(parent) = full.parent() {
            fs::create_dir_all(parent).map_err(|e| CoreError::Storage(e.to_string()))?;
        }
        fs::write(&full, &f.content).map_err(|e| CoreError::Storage(e.to_string()))?;
    }
    Ok(())
}

fn dimension_to_str(d: GameDimension) -> &'static str {
    match d {
        GameDimension::TwoD => "2d",
        GameDimension::ThreeD => "3d",
    }
}

fn str_to_dimension(s: &str) -> GameDimension {
    match s {
        "3d" => GameDimension::ThreeD,
        _ => GameDimension::TwoD,
    }
}

fn status_to_str(s: RevisionStatus) -> &'static str {
    match s {
        RevisionStatus::Ready => "ready",
        RevisionStatus::Staging => "staging",
        RevisionStatus::Failed => "failed",
    }
}

fn str_to_status(s: &str) -> RevisionStatus {
    match s {
        "staging" => RevisionStatus::Staging,
        "failed" => RevisionStatus::Failed,
        _ => RevisionStatus::Ready,
    }
}

fn parse_dt(s: &str) -> DateTime<Utc> {
    DateTime::parse_from_rfc3339(s)
        .map(|d| d.with_timezone(&Utc))
        .unwrap_or_else(|_| Utc::now())
}

#[cfg(test)]
mod tests {
    use super::*;
    use pf_core::AiProviderKind;

    fn temp_storage() -> (PathBuf, Storage) {
        let dir = std::env::temp_dir().join(format!("pf_storage_test_{}", new_id()));
        let storage = Storage::open(&dir).unwrap();
        (dir, storage)
    }

    #[test]
    fn project_lifecycle_revisions_rollback_and_remix() {
        let (dir, storage) = temp_storage();

        let initial_files = vec![
            GameFile {
                path: "index.html".into(),
                content: "<html>v1</html>".into(),
            },
            GameFile {
                path: "style.css".into(),
                content: "body{}".into(),
            },
        ];

        let (proj, rev1) = storage
            .create_project(
                "Neon Runner".into(),
                "2D arcade".into(),
                GameDimension::TwoD,
                &initial_files,
                "Initial".into(),
            )
            .unwrap();

        assert_eq!(storage.list_projects().unwrap().len(), 1);
        assert_eq!(proj.active_revision_id, rev1.id);

        // Create rev2 overriding only index.html; style.css must be inherited
        let rev2 = storage
            .create_revision(
                &proj.id,
                Some(rev1.id.clone()),
                "Updated html".into(),
                &[GameFile {
                    path: "index.html".into(),
                    content: "<html>v2</html>".into(),
                }],
                true,
            )
            .unwrap();
        assert_eq!(rev2.number, 2);

        let rev2_files = storage.read_revision_files(&proj.id, &rev2.id).unwrap();
        assert_eq!(rev2_files.len(), 2);
        let html = rev2_files.iter().find(|f| f.path == "index.html").unwrap();
        assert_eq!(html.content, "<html>v2</html>");

        // Rollback to rev1
        let rolled = storage.set_active_revision(&proj.id, &rev1.id).unwrap();
        assert_eq!(rolled.active_revision_id, rev1.id);

        // Remix project
        let (remixed, remix_rev) = storage
            .remix_project(&proj.id, "Neon Runner Remix".into())
            .unwrap();
        assert_ne!(remixed.id, proj.id);
        assert_eq!(remixed.active_revision_id, remix_rev.id);
        assert_eq!(storage.list_projects().unwrap().len(), 2);

        // Delete original
        storage.delete_project(&proj.id).unwrap();
        assert_eq!(storage.list_projects().unwrap().len(), 1);

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn rejects_path_traversal_and_persists_ai_config() {
        let (dir, storage) = temp_storage();

        assert!(sanitize_rel_path("../secret.txt").is_err());
        assert!(sanitize_rel_path("a/../../etc/passwd").is_err());
        assert!(sanitize_rel_path("").is_err());
        assert!(sanitize_rel_path("/").is_err());
        assert_eq!(
            sanitize_rel_path("/abs/path.js").unwrap(),
            PathBuf::from("abs").join("path.js")
        );
        assert_eq!(
            sanitize_rel_path("assets/sprites/hero.png").unwrap(),
            PathBuf::from("assets").join("sprites").join("hero.png")
        );

        let cfg = AiConfig {
            provider: AiProviderKind::Gemini,
            api_key: "test-key".into(),
            model: "gemini-2.5-flash".into(),
            base_url: None,
        };
        storage.save_ai_config(&cfg).unwrap();
        let loaded = storage.load_ai_config().unwrap().unwrap();
        assert_eq!(loaded.api_key, "test-key");
        assert_eq!(loaded.model, "gemini-2.5-flash");

        let _ = fs::remove_dir_all(&dir);
    }
}

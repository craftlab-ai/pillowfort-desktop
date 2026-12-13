use pf_core::{CoreError, CoreResult};
use std::fs::File;
use std::io::{Read, Write};
use std::path::Path;
use walkdir::WalkDir;
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipWriter};

/// Empacota todos os arquivos da revisão ativa de um jogo em um arquivo .zip autocontido.
pub fn export_revision_to_zip(revision_dir: &Path, output_zip_path: &Path) -> CoreResult<usize> {
    if !revision_dir.exists() {
        return Err(CoreError::Export(format!(
            "revision directory does not exist: {}",
            revision_dir.display()
        )));
    }

    if let Some(parent) = output_zip_path.parent() {
        std::fs::create_dir_all(parent).map_err(|e| CoreError::Export(e.to_string()))?;
    }

    let file = File::create(output_zip_path).map_err(|e| CoreError::Export(e.to_string()))?;
    let mut zip = ZipWriter::new(file);
    let options = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);

    let mut count = 0usize;
    let mut buffer = Vec::new();

    for entry in WalkDir::new(revision_dir).into_iter().filter_map(|e| e.ok()) {
        if entry.file_type().is_file() {
            let rel = entry
                .path()
                .strip_prefix(revision_dir)
                .map_err(|e| CoreError::Export(e.to_string()))?;
            let name = rel.to_string_lossy().replace('\\', "/");

            zip.start_file(name, options)
                .map_err(|e| CoreError::Export(e.to_string()))?;

            buffer.clear();
            let mut src = File::open(entry.path()).map_err(|e| CoreError::Export(e.to_string()))?;
            src.read_to_end(&mut buffer)
                .map_err(|e| CoreError::Export(e.to_string()))?;
            zip.write_all(&buffer)
                .map_err(|e| CoreError::Export(e.to_string()))?;
            count += 1;
        }
    }

    zip.finish().map_err(|e| CoreError::Export(e.to_string()))?;
    Ok(count)
}

#[cfg(test)]
mod tests {
    use super::*;
    use zip::ZipArchive;

    #[test]
    fn exports_nested_revision_files_into_valid_zip() {
        let base = std::env::temp_dir().join(format!("pf_exp_test_{}", pf_core::new_id()));
        let rev_dir = base.join("rev");
        std::fs::create_dir_all(rev_dir.join("assets")).unwrap();
        std::fs::write(rev_dir.join("index.html"), "<h1>Game</h1>").unwrap();
        std::fs::write(rev_dir.join("assets").join("meta.json"), r#"{"v":1}"#).unwrap();

        let out_zip = base.join("out").join("game.zip");
        let count = export_revision_to_zip(&rev_dir, &out_zip).unwrap();
        assert_eq!(count, 2);
        assert!(out_zip.exists());

        let file = File::open(&out_zip).unwrap();
        let mut archive = ZipArchive::new(file).unwrap();
        assert_eq!(archive.len(), 2);

        let mut html = String::new();
        archive
            .by_name("index.html")
            .unwrap()
            .read_to_string(&mut html)
            .unwrap();
        assert_eq!(html, "<h1>Game</h1>");

        let mut meta = String::new();
        archive
            .by_name("assets/meta.json")
            .unwrap()
            .read_to_string(&mut meta)
            .unwrap();
        assert_eq!(meta, r#"{"v":1}"#);

        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn returns_error_for_missing_revision_dir() {
        let missing = std::env::temp_dir().join(format!("pf_missing_{}", pf_core::new_id()));
        let out_zip = std::env::temp_dir().join(format!("pf_missing_{}.zip", pf_core::new_id()));
        assert!(export_revision_to_zip(&missing, &out_zip).is_err());
    }
}

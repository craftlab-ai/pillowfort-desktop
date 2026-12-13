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

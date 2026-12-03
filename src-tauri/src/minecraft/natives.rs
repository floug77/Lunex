
use crate::error::{AppError, Result};
use crate::minecraft::manifest::{
    library_allowed, maven_to_path, native_classifier, Library, ResolvedVersion,
};
use crate::state::paths::Paths;
use std::io::Read;
use std::path::{Path, PathBuf};

pub fn extract_natives(
    resolved: &ResolvedVersion,
    paths: &Paths,
    natives_dir: &Path,
) -> Result<usize> {
    std::fs::create_dir_all(natives_dir)
        .map_err(|e| AppError::io("Не удалось создать папку нативов", e))?;
    let mut extracted = 0usize;

    for library in &resolved.libraries {
        if !library_allowed(library) {
            continue;
        }
        let Some(classifier) = native_classifier(library) else {
            continue;
        };
        let Some(jar) = native_jar_path(library, &classifier, paths) else {
            continue;
        };
        if !jar.is_file() {
            tracing::warn!("Нативная библиотека не найдена: {}", jar.display());
            continue;
        }
        extracted += extract_jar(&jar, natives_dir, library.extract.as_ref())?;
    }
    Ok(extracted)
}

fn native_jar_path(library: &Library, classifier: &str, paths: &Paths) -> Option<PathBuf> {
    if let Some(downloads) = &library.downloads {
        if let Some(artifacts) = &downloads.classifiers {
            if let Some(artifact) = artifacts.get(classifier) {
                if let Some(path) = &artifact.path {
                    return Some(paths.libraries().join(path));
                }
            }
        }
    }
    let name = format!("{}:{classifier}", library.name);
    maven_to_path(&name).ok().map(|path| paths.libraries().join(path))
}

fn extract_jar(
    jar: &Path,
    target: &Path,
    extract: Option<&crate::minecraft::manifest::Extract>,
) -> Result<usize> {
    let file = std::fs::File::open(jar)
        .map_err(|e| AppError::io(format!("Не удалось открыть {}", jar.display()), e))?;
    let mut archive = zip::ZipArchive::new(file)
        .map_err(|e| AppError::new("zip", format!("Повреждён архив {}: {e}", jar.display())))?;
    let mut count = 0;
    for index in 0..archive.len() {
        let mut entry = archive.by_index(index)?;
        let Some(name) = entry.enclosed_name() else {
            continue;
        };
        let name_str = name.to_string_lossy().replace('\\', "/");
        if name_str.starts_with("META-INF/") || entry.is_dir() {
            continue;
        }
        if let Some(extract) = extract {
            if extract
                .exclude
                .iter()
                .any(|exclude| name_str.starts_with(exclude))
            {
                continue;
            }
        }
        let dest = target.join(&*name);
        if let Some(parent) = dest.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let mut out = std::fs::File::create(&dest)
            .map_err(|e| AppError::io(format!("Не удалось извлечь {}", dest.display()), e))?;
        let mut buffer = vec![0u8; 64 * 1024];
        loop {
            let read = entry.read(&mut buffer)?;
            if read == 0 {
                break;
            }
            std::io::Write::write_all(&mut out, &buffer[..read])?;
        }
        count += 1;
    }
    Ok(count)
}

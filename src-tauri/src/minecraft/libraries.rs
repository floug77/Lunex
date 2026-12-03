
use crate::download::DownloadFile;
use crate::error::Result;
use crate::minecraft::manifest::{
    artifact_sha1, artifact_size, library_artifact_url, library_allowed, maven_to_path,
    native_classifier, Library, ResolvedVersion,
};
use crate::state::paths::Paths;
use std::path::PathBuf;

pub fn library_downloads(resolved: &ResolvedVersion, paths: &Paths) -> Result<Vec<DownloadFile>> {
    let mut files = Vec::new();
    for library in &resolved.libraries {
        if !library_allowed(library) {
            continue;
        }
        let path = maven_to_path(&library.name)?;
        let dest = paths.libraries().join(&path);
        if let Some(downloads) = &library.downloads {
            if let Some(artifact) = &downloads.artifact {
                files.push(make_file(
                    artifact.url.clone(),
                    dest,
                    artifact.sha1.clone(),
                    artifact.size,
                ));
            }
        } else if let Some(url) = library_artifact_url(library, &path) {
            files.push(DownloadFile::new(url, dest));
        }

        if let Some(classifier) = native_classifier(library) {
            if let Some(downloads) = &library.downloads {
                if let Some(artifacts) = &downloads.classifiers {
                    if let Some(artifact) = artifacts.get(&classifier) {
                        let classifier_path = match &artifact.path {
                            Some(path) => PathBuf::from(path),
                            None => {
                                let mut name = library.name.clone();
                                name.push_str(&format!(":{classifier}"));
                                maven_to_path(&name)?
                            }
                        };
                        files.push(make_file(
                            artifact.url.clone(),
                            paths.libraries().join(classifier_path),
                            artifact.sha1.clone(),
                            artifact.size,
                        ));
                    }
                }
            }
        }
    }
    Ok(files)
}

pub fn classpath(resolved: &ResolvedVersion, paths: &Paths) -> Result<Vec<PathBuf>> {
    let mut result = Vec::new();
    for library in &resolved.libraries {
        if !library_allowed(library) {
            continue;
        }
        let path = maven_to_path(&library.name)?;
        let dest = paths.libraries().join(&path);
        if native_classifier(library).is_some() && library.downloads.as_ref().and_then(|d| d.artifact.as_ref()).is_none() {
            continue;
        }
        if dest.is_file() {
            result.push(dest);
        } else if let Some(downloads) = &library.downloads {
            if let Some(artifact) = &downloads.artifact {
                if let Some(path) = &artifact.path {
                    let alternative = paths.libraries().join(path);
                    if alternative.is_file() {
                        result.push(alternative);
                    }
                }
            }
        }
    }
    Ok(result)
}

pub fn expected_library_hashes(resolved: &ResolvedVersion) -> Vec<(String, Option<String>)> {
    let mut result = Vec::new();
    for library in &resolved.libraries {
        if !library_allowed(library) {
            continue;
        }
        if let Ok(path) = maven_to_path(&library.name) {
            result.push((path.to_string_lossy().to_string(), artifact_sha1(library)));
        }
    }
    result
}

pub fn library_size(library: &Library) -> Option<u64> {
    artifact_size(library)
}

fn make_file(
    url: String,
    dest: PathBuf,
    sha1: Option<String>,
    size: Option<u64>,
) -> DownloadFile {
    let mut file = DownloadFile::new(url, dest);
    file.sha1 = sha1.filter(|value| !value.is_empty());
    file.size = size;
    file
}

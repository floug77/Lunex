use crate::content::{
    ContentFile, ContentProvider, Dependency, GalleryImage, ProjectDetail, ProjectLink,
    ProjectSummary, ProjectVersion, SearchQuery, SearchResult,
};
use crate::error::{AppError, Result};
use async_trait::async_trait;

const API: &str = "https://api.curseforge.com/v1";
const GAME_ID: u32 = 432;

pub struct CurseForgeProvider {
    http: reqwest::Client,
    api_key: String,
}

impl CurseForgeProvider {
    pub fn new(http: reqwest::Client, api_key: String) -> Self {
        Self { http, api_key }
    }

    fn get(&self, url: &str) -> reqwest::RequestBuilder {
        self.http.get(url).header("x-api-key", &self.api_key)
    }

    async fn json(&self, request: reqwest::RequestBuilder, context: &str) -> Result<serde_json::Value> {
        let response = request.send().await?;
        let status = response.status();
        if status == reqwest::StatusCode::FORBIDDEN {
            return Err(AppError::new(
                "curseforge_key",
                "CurseForge отклонил API-ключ. Проверьте ключ в настройках.",
            ));
        }
        if !status.is_success() {
            return Err(AppError::new(
                "curseforge",
                format!("{context}: CurseForge вернул HTTP {status}"),
            ));
        }
        Ok(response.json().await?)
    }
}

fn class_id(kind: &str) -> u32 {
    match kind {
        "modpack" => 4471,
        "resourcepack" => 12,
        "shader" => 6552,
        "datapack" => 6945,
        "plugin" => 5,
        _ => 6,
    }
}

fn kind_from_class(class: u64) -> &'static str {
    match class {
        4471 => "modpack",
        12 => "resourcepack",
        6552 => "shader",
        6945 => "datapack",
        5 => "plugin",
        _ => "mod",
    }
}

fn loader_type(loader: &str) -> Option<u32> {
    match loader {
        "forge" => Some(1),
        "fabric" => Some(4),
        "quilt" => Some(5),
        "neoforge" => Some(6),
        _ => None,
    }
}

fn loader_name(value: &str) -> Option<&'static str> {
    match value.to_lowercase().as_str() {
        "forge" => Some("forge"),
        "fabric" => Some("fabric"),
        "quilt" => Some("quilt"),
        "neoforge" => Some("neoforge"),
        _ => None,
    }
}

fn map_mod(value: &serde_json::Value) -> ProjectSummary {
    let class = value["classId"].as_u64().unwrap_or(6);
    let mut game_versions = Vec::new();
    let mut loaders = Vec::new();
    if let Some(indexes) = value["latestFilesIndexes"].as_array() {
        for index in indexes {
            if let Some(version) = index["gameVersion"].as_str() {
                if !game_versions.iter().any(|v| v == version) {
                    game_versions.push(version.to_string());
                }
            }
            if let Some(loader) = index["modLoader"].as_u64() {
                let name = match loader {
                    1 => "forge",
                    4 => "fabric",
                    5 => "quilt",
                    6 => "neoforge",
                    _ => continue,
                };
                if !loaders.iter().any(|l: &String| l == name) {
                    loaders.push(name.to_string());
                }
            }
        }
    }
    ProjectSummary {
        id: value["id"].as_u64().unwrap_or(0).to_string(),
        source: "curseforge".into(),
        slug: value["slug"].as_str().unwrap_or_default().to_string(),
        name: value["name"].as_str().unwrap_or_default().to_string(),
        summary: value["summary"].as_str().unwrap_or_default().to_string(),
        icon_url: value["logo"]["url"]
            .as_str()
            .or_else(|| value["logo"]["thumbnailUrl"].as_str())
            .map(|s| s.to_string()),
        author: value["authors"][0]["name"]
            .as_str()
            .unwrap_or_default()
            .to_string(),
        downloads: value["downloadCount"].as_u64().unwrap_or(0),
        followers: value["thumbsUpCount"].as_u64().unwrap_or(0),
        categories: value["categories"]
            .as_array()
            .map(|items| {
                items
                    .iter()
                    .filter_map(|item| item["name"].as_str().map(|s| s.to_string()))
                    .collect()
            })
            .unwrap_or_default(),
        project_type: kind_from_class(class).to_string(),
        updated: value["dateModified"].as_str().map(|s| s.to_string()),
        game_versions,
        loaders,
    }
}

fn map_file(value: &serde_json::Value, primary: bool) -> ContentFile {
    let sha1 = value["hashes"]
        .as_array()
        .and_then(|hashes| {
            hashes
                .iter()
                .find(|hash| hash["algo"].as_u64() == Some(1))
                .and_then(|hash| hash["value"].as_str())
                .map(|s| s.to_string())
        });
    ContentFile {
        url: value["downloadUrl"].as_str().map(|s| s.to_string()),
        filename: value["fileName"].as_str().unwrap_or_default().to_string(),
        size: value["fileLength"].as_u64().unwrap_or(0),
        primary,
        sha1,
        sha512: None,
    }
}

fn map_file_version(value: &serde_json::Value) -> ProjectVersion {
    ProjectVersion {
        id: value["id"].as_u64().unwrap_or(0).to_string(),
        project_id: value["modId"].as_u64().unwrap_or(0).to_string(),
        name: value["displayName"].as_str().unwrap_or_default().to_string(),
        version_number: value["displayName"]
            .as_str()
            .or_else(|| value["fileName"].as_str())
            .unwrap_or_default()
            .to_string(),
        changelog: None,
        game_versions: value["gameVersions"]
            .as_array()
            .map(|items| {
                items
                    .iter()
                    .filter_map(|item| item.as_str())
                    .filter(|item| item.chars().next().map(|c| c.is_ascii_digit()).unwrap_or(false))
                    .map(|s| s.to_string())
                    .collect()
            })
            .unwrap_or_default(),
        loaders: value["gameVersions"]
            .as_array()
            .map(|items| {
                items
                    .iter()
                    .filter_map(|item| item.as_str().and_then(loader_name))
                    .map(|s| s.to_string())
                    .collect()
            })
            .unwrap_or_default(),
        date_published: value["fileDate"].as_str().map(|s| s.to_string()),
        downloads: value["downloadCount"].as_u64().unwrap_or(0),
        files: vec![map_file(value, true)],
        dependencies: value["dependencies"]
            .as_array()
            .map(|deps| {
                deps.iter()
                    .map(|dep| Dependency {
                        project_id: dep["modId"].as_u64().map(|id| id.to_string()),
                        version_id: None,
                        kind: match dep["relationType"].as_u64().unwrap_or(3) {
                            2 => "optional",
                            5 => "incompatible",
                            1 | 6 => "embedded",
                            _ => "required",
                        }
                        .to_string(),
                        name: None,
                    })
                    .collect()
            })
            .unwrap_or_default(),
        version_type: value["releaseType"].as_u64().map(|kind| match kind {
            2 => "beta".to_string(),
            3 => "alpha".to_string(),
            _ => "release".to_string(),
        }),
    }
}

#[async_trait]
impl ContentProvider for CurseForgeProvider {
    fn source(&self) -> &'static str {
        "curseforge"
    }

    async fn search(&self, query: &SearchQuery) -> Result<SearchResult> {
        let sort_field = match query.sort.as_str() {
            "downloads" => 6,
            "updated" => 3,
            "newest" => 11,
            _ => 2,
        };
        let mut request = self
            .get(&format!("{API}/mods/search"))
            .query(&[
                ("gameId", GAME_ID.to_string()),
                ("classId", class_id(&query.project_type).to_string()),
                ("searchFilter", query.query.clone()),
                ("sortField", sort_field.to_string()),
                ("sortOrder", "desc".to_string()),
                ("index", query.offset.to_string()),
                ("pageSize", query.limit.min(50).to_string()),
            ]);
        if let Some(version) = query.game_version.as_ref().filter(|v| !v.is_empty()) {
            request = request.query(&[("gameVersion", version.clone())]);
        }
        if let Some(loader) = query.loader.as_deref().and_then(loader_type) {
            request = request.query(&[("modLoaderType", loader.to_string())]);
        }

        let value = self.json(request, "Поиск").await?;
        let hits = value["data"]
            .as_array()
            .map(|items| items.iter().map(map_mod).collect())
            .unwrap_or_default();
        Ok(SearchResult {
            hits,
            total: value["pagination"]["totalCount"].as_u64().unwrap_or(0),
            offset: query.offset,
            source: "curseforge".into(),
            warning: None,
        })
    }

    async fn project(&self, id: &str) -> Result<ProjectDetail> {
        let value = self
            .json(self.get(&format!("{API}/mods/{id}")), "Проект")
            .await?;
        let data = &value["data"];
        let mut project = map_mod(data);
        project.id = id.to_string();

        let body = match self
            .json(self.get(&format!("{API}/mods/{id}/description")), "Описание")
            .await
        {
            Ok(value) => value["data"].as_str().unwrap_or_default().to_string(),
            Err(_) => data["summary"].as_str().unwrap_or_default().to_string(),
        };

        let gallery = data["screenshots"]
            .as_array()
            .map(|items| {
                items
                    .iter()
                    .map(|item| GalleryImage {
                        url: item["url"]
                            .as_str()
                            .or_else(|| item["thumbnailUrl"].as_str())
                            .unwrap_or_default()
                            .to_string(),
                        title: item["title"].as_str().map(|s| s.to_string()),
                        description: item["description"].as_str().map(|s| s.to_string()),
                        featured: false,
                    })
                    .collect()
            })
            .unwrap_or_default();

        let mut links = Vec::new();
        if let Some(url) = data["links"]["websiteUrl"].as_str() {
            links.push(ProjectLink {
                label: "CurseForge".into(),
                url: url.to_string(),
            });
        }
        if let Some(url) = data["links"]["sourceUrl"].as_str() {
            if !url.is_empty() {
                links.push(ProjectLink {
                    label: "Исходный код".into(),
                    url: url.to_string(),
                });
            }
        }
        if let Some(url) = data["links"]["issuesUrl"].as_str() {
            if !url.is_empty() {
                links.push(ProjectLink {
                    label: "Issues".into(),
                    url: url.to_string(),
                });
            }
        }

        Ok(ProjectDetail {
            project,
            body,
            gallery,
            links,
            license: data["license"].as_str().map(|s| s.to_string()),
        })
    }

    async fn versions(
        &self,
        project_id: &str,
        game_version: Option<&str>,
        loader: Option<&str>,
        _project_type: &str,
    ) -> Result<Vec<ProjectVersion>> {
        let mut request = self
            .get(&format!("{API}/mods/{project_id}/files"))
            .query(&[("pageSize", "50".to_string())]);
        if let Some(version) = game_version.filter(|v| !v.is_empty()) {
            request = request.query(&[("gameVersion", version.to_string())]);
        }
        if let Some(loader) = loader.and_then(loader_type) {
            request = request.query(&[("modLoaderType", loader.to_string())]);
        }
        let value = self.json(request, "Версии").await?;
        let mut versions: Vec<ProjectVersion> = value["data"]
            .as_array()
            .map(|items| items.iter().map(map_file_version).collect())
            .unwrap_or_default();
        versions.sort_by(|a, b| b.date_published.cmp(&a.date_published));
        Ok(versions)
    }

    async fn version(&self, project_id: &str, version_id: &str) -> Result<ProjectVersion> {
        let value = self
            .json(
                self.get(&format!("{API}/mods/{project_id}/files/{version_id}")),
                "Файл",
            )
            .await?;
        Ok(map_file_version(&value["data"]))
    }

    fn project_url(&self, project: &ProjectSummary) -> String {
        let section = match project.project_type.as_str() {
            "modpack" => "modpacks",
            "resourcepack" => "texture-packs",
            "shader" => "shaders",
            "datapack" => "data-packs",
            "plugin" => "bukkit-plugins",
            _ => "mc-mods",
        };
        format!(
            "https://www.curseforge.com/minecraft/{section}/{}",
            project.slug
        )
    }
}

pub async fn latest_compatible_file(
    http: &reqwest::Client,
    api_key: &str,
    project_id: &str,
    game_version: &str,
    loader: Option<&str>,
) -> Result<Option<ProjectVersion>> {
    let provider = CurseForgeProvider::new(http.clone(), api_key.to_string());
    let versions = provider
        .versions(project_id, Some(game_version), loader, "mod")
        .await?;
    Ok(versions.into_iter().next())
}

pub async fn latest_compatible_file_for_channel(
    http: &reqwest::Client,
    api_key: &str,
    project_id: &str,
    game_version: &str,
    loader: Option<&str>,
    allowed: &[&str],
) -> Result<Option<ProjectVersion>> {
    let provider = CurseForgeProvider::new(http.clone(), api_key.to_string());
    let versions = provider
        .versions(project_id, Some(game_version), loader, "mod")
        .await?;
    Ok(versions.into_iter().find(|version| {
        let kind = version.version_type.as_deref().unwrap_or("release");
        allowed.iter().any(|item| item.eq_ignore_ascii_case(kind))
    }))
}

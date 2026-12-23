
use crate::content::{
    ContentFile, ContentProvider, Dependency, GalleryImage, ProjectDetail, ProjectLink,
    ProjectSummary, ProjectVersion, SearchQuery, SearchResult,
};
use crate::error::{AppError, Result};
use async_trait::async_trait;
use serde_json::json;

const API: &str = "https://api.modrinth.com/v2";

pub struct ModrinthProvider {
    http: reqwest::Client,
    user_agent: String,
}

impl ModrinthProvider {
    pub fn new(http: reqwest::Client, user_agent: String) -> Self {
        Self {
            http,
            user_agent: if user_agent.trim().is_empty() {
                format!(
                    "LunexLauncher/{} (lunex-launcher)",
                    env!("CARGO_PKG_VERSION")
                )
            } else {
                user_agent
            },
        }
    }

    fn request(&self, url: &str) -> reqwest::RequestBuilder {
        self.http.get(url).header("User-Agent", &self.user_agent)
    }
}

fn map_project(value: &serde_json::Value) -> ProjectSummary {
    ProjectSummary {
        id: value["project_id"]
            .as_str()
            .or_else(|| value["id"].as_str())
            .unwrap_or_default()
            .to_string(),
        source: "modrinth".into(),
        slug: value["slug"].as_str().unwrap_or_default().to_string(),
        name: value["title"].as_str().unwrap_or_default().to_string(),
        summary: value["description"].as_str().unwrap_or_default().to_string(),
        icon_url: value["icon_url"].as_str().map(|s| s.to_string()),
        author: value["author"].as_str().unwrap_or_default().to_string(),
        downloads: value["downloads"].as_u64().unwrap_or(0),
        followers: value["followers"].as_u64().unwrap_or(0),
        categories: value["categories"]
            .as_array()
            .map(|items| {
                items
                    .iter()
                    .filter_map(|item| item.as_str().map(|s| s.to_string()))
                    .collect()
            })
            .unwrap_or_default(),
        project_type: value["project_type"]
            .as_str()
            .unwrap_or("mod")
            .to_string(),
        updated: value["date_modified"]
            .as_str()
            .or_else(|| value["updated"].as_str())
            .map(|s| s.to_string()),
        game_versions: value["versions"]
            .as_array()
            .or_else(|| value["game_versions"].as_array())
            .map(|items| {
                items
                    .iter()
                    .filter_map(|item| item.as_str().map(|s| s.to_string()))
                    .collect()
            })
            .unwrap_or_default(),
        loaders: value["loaders"]
            .as_array()
            .map(|items| {
                items
                    .iter()
                    .filter_map(|item| item.as_str().map(|s| s.to_string()))
                    .collect()
            })
            .unwrap_or_default(),
    }
}

fn map_version(value: &serde_json::Value) -> ProjectVersion {
    ProjectVersion {
        id: value["id"].as_str().unwrap_or_default().to_string(),
        project_id: value["project_id"].as_str().unwrap_or_default().to_string(),
        name: value["name"].as_str().unwrap_or_default().to_string(),
        version_number: value["version_number"]
            .as_str()
            .unwrap_or_default()
            .to_string(),
        changelog: value["changelog"].as_str().map(|s| s.to_string()),
        game_versions: value["game_versions"]
            .as_array()
            .map(|items| {
                items
                    .iter()
                    .filter_map(|item| item.as_str().map(|s| s.to_string()))
                    .collect()
            })
            .unwrap_or_default(),
        loaders: value["loaders"]
            .as_array()
            .map(|items| {
                items
                    .iter()
                    .filter_map(|item| item.as_str().map(|s| s.to_string()))
                    .collect()
            })
            .unwrap_or_default(),
        date_published: value["date_published"].as_str().map(|s| s.to_string()),
        downloads: value["downloads"].as_u64().unwrap_or(0),
        files: value["files"]
            .as_array()
            .map(|files| {
                files
                    .iter()
                    .map(|file| ContentFile {
                        url: file["url"].as_str().map(|s| s.to_string()),
                        filename: file["filename"].as_str().unwrap_or_default().to_string(),
                        size: file["size"].as_u64().unwrap_or(0),
                        primary: file["primary"].as_bool().unwrap_or(false),
                        sha1: file["hashes"]["sha1"].as_str().map(|s| s.to_string()),
                        sha512: file["hashes"]["sha512"].as_str().map(|s| s.to_string()),
                    })
                    .collect()
            })
            .unwrap_or_default(),
        dependencies: value["dependencies"]
            .as_array()
            .map(|deps| {
                deps.iter()
                    .map(|dep| Dependency {
                        project_id: dep["project_id"].as_str().map(|s| s.to_string()),
                        version_id: dep["version_id"].as_str().map(|s| s.to_string()),
                        kind: dep["dependency_type"]
                            .as_str()
                            .unwrap_or("required")
                            .to_string(),
                        name: dep["file_name"].as_str().map(|s| s.to_string()),
                    })
                    .collect()
            })
            .unwrap_or_default(),
        version_type: value["version_type"]
            .as_str()
            .map(|value| value.to_lowercase()),
    }
}

#[async_trait]
impl ContentProvider for ModrinthProvider {
    fn source(&self) -> &'static str {
        "modrinth"
    }

    async fn search(&self, query: &SearchQuery) -> Result<SearchResult> {
        let mut facets: Vec<Vec<String>> = Vec::new();
        facets.push(vec![format!("project_type:{}", query.project_type)]);
        if let Some(version) = query.game_version.as_ref().filter(|v| !v.is_empty()) {
            facets.push(vec![format!("versions:{version}")]);
        }
        if let Some(loader) = query.loader.as_ref().filter(|l| !l.is_empty() && *l != "vanilla") {
            facets.push(vec![format!("categories:{loader}")]);
        }
        if let Some(category) = query.category.as_ref().filter(|c| !c.is_empty()) {
            facets.push(vec![format!("categories:{category}")]);
        }

        let index = match query.sort.as_str() {
            "downloads" => "downloads",
            "follows" => "follows",
            "newest" => "newest",
            "updated" => "updated",
            _ => "relevance",
        };
        let facets_json = serde_json::to_string(&facets)?;

        let response = self
            .request(&format!("{API}/search"))
            .query(&[
                ("query", query.query.as_str()),
                ("facets", facets_json.as_str()),
                ("index", index),
                ("offset", &query.offset.to_string()),
                ("limit", &query.limit.min(100).to_string()),
            ])
            .send()
            .await?;
        if response.status() == reqwest::StatusCode::TOO_MANY_REQUESTS {
            return Err(AppError::new(
                "rate_limit",
                "Modrinth ограничил частоту запросов. Подождите несколько секунд.",
            ));
        }
        if !response.status().is_success() {
            return Err(AppError::new(
                "modrinth",
                format!("Поиск Modrinth вернул HTTP {}", response.status()),
            ));
        }
        let value: serde_json::Value = response.json().await?;
        let hits = value["hits"]
            .as_array()
            .map(|items| items.iter().map(map_project).collect())
            .unwrap_or_default();
        Ok(SearchResult {
            hits,
            total: value["total_hits"].as_u64().unwrap_or(0),
            offset: query.offset,
            source: "modrinth".into(),
            warning: None,
        })
    }

    async fn project(&self, id: &str) -> Result<ProjectDetail> {
        let response = self.request(&format!("{API}/project/{id}")).send().await?;
        if response.status() == reqwest::StatusCode::NOT_FOUND {
            return Err(AppError::not_found("Проект не найден на Modrinth"));
        }
        if !response.status().is_success() {
            return Err(AppError::new(
                "modrinth",
                format!("Modrinth вернул HTTP {}", response.status()),
            ));
        }
        let value: serde_json::Value = response.json().await?;
        let mut project = map_project(&value);
        project.id = value["id"].as_str().unwrap_or(id).to_string();
        project.game_versions = value["game_versions"]
            .as_array()
            .map(|items| {
                items
                    .iter()
                    .filter_map(|item| item.as_str().map(|s| s.to_string()))
                    .collect()
            })
            .unwrap_or_default();
        project.loaders = value["loaders"]
            .as_array()
            .map(|items| {
                items
                    .iter()
                    .filter_map(|item| item.as_str().map(|s| s.to_string()))
                    .collect()
            })
            .unwrap_or_default();
        project.updated = value["updated"].as_str().map(|s| s.to_string());

        if let Some(team_id) = value["team"].as_str() {
            if let Ok(response) = self.request(&format!("{API}/team/{team_id}/members")).send().await {
                if let Ok(members) = response.json::<serde_json::Value>().await {
                    if let Some(members) = members.as_array() {
                        if let Some(owner) = members.iter().find(|member| {
                            member["role"].as_str() == Some("Owner")
                        }).or_else(|| members.first()) {
                            project.author = owner["user"]["username"]
                                .as_str()
                                .unwrap_or_default()
                                .to_string();
                        }
                    }
                }
            }
        }

        let gallery = value["gallery"]
            .as_array()
            .map(|items| {
                items
                    .iter()
                    .map(|item| GalleryImage {
                        url: item["url"].as_str().unwrap_or_default().to_string(),
                        title: item["title"].as_str().map(|s| s.to_string()),
                        description: item["description"].as_str().map(|s| s.to_string()),
                        featured: item["featured"].as_bool().unwrap_or(false),
                    })
                    .collect()
            })
            .unwrap_or_default();

        let mut links = Vec::new();
        for (label, key) in [
            ("Исходный код", "source_url"),
            ("Issues", "issues_url"),
            ("Wiki", "wiki_url"),
            ("Discord", "discord_url"),
        ] {
            if let Some(url) = value[key].as_str() {
                links.push(ProjectLink {
                    label: label.into(),
                    url: url.to_string(),
                });
            }
        }
        if let Some(donations) = value["donation_urls"].as_array() {
            for donation in donations {
                if let Some(url) = donation["url"].as_str() {
                    links.push(ProjectLink {
                        label: donation["platform"]
                            .as_str()
                            .unwrap_or("Поддержать")
                            .to_string(),
                        url: url.to_string(),
                    });
                }
            }
        }

        Ok(ProjectDetail {
            project,
            body: value["body"].as_str().unwrap_or_default().to_string(),
            gallery,
            links,
            license: value["license"]["name"].as_str().map(|s| s.to_string()),
        })
    }

    async fn versions(
        &self,
        project_id: &str,
        game_version: Option<&str>,
        loader: Option<&str>,
        _project_type: &str,
    ) -> Result<Vec<ProjectVersion>> {
        let mut request = self.request(&format!("{API}/project/{project_id}/version"));
        if let Some(version) = game_version.filter(|v| !v.is_empty()) {
            request = request.query(&[("game_versions", serde_json::to_string(&[version])?)]);
        }
        if let Some(loader) = loader.filter(|l| !l.is_empty() && *l != "vanilla") {
            request = request.query(&[("loaders", serde_json::to_string(&[loader])?)]);
        }
        let response = request.send().await?;
        if !response.status().is_success() {
            return Err(AppError::new(
                "modrinth",
                format!("Не удалось получить версии (HTTP {})", response.status()),
            ));
        }
        let values: Vec<serde_json::Value> = response.json().await?;
        Ok(values.iter().map(map_version).collect())
    }

    async fn version(&self, _project_id: &str, version_id: &str) -> Result<ProjectVersion> {
        let response = self
            .request(&format!("{API}/version/{version_id}"))
            .send()
            .await?;
        if !response.status().is_success() {
            return Err(AppError::new(
                "modrinth",
                format!("Версия не найдена (HTTP {})", response.status()),
            ));
        }
        let value: serde_json::Value = response.json().await?;
        Ok(map_version(&value))
    }

    fn project_url(&self, project: &ProjectSummary) -> String {
        format!(
            "https://modrinth.com/{}/{}",
            project.project_type, project.slug
        )
    }
}

pub async fn versions_by_hash_map(
    http: &reqwest::Client,
    user_agent: &str,
    hashes: &[String],
) -> Result<std::collections::HashMap<String, ProjectVersion>> {
    let value = versions_by_hashes(http, user_agent, hashes).await?;
    let mut result = std::collections::HashMap::new();
    if let Some(map) = value.as_object() {
        for (hash, version) in map {
            let parsed = map_version(version);
            if !parsed.id.is_empty() && !parsed.project_id.is_empty() {
                result.insert(hash.to_lowercase(), parsed);
            }
        }
    }
    Ok(result)
}

pub async fn versions_by_hashes(
    http: &reqwest::Client,
    user_agent: &str,
    hashes: &[String],
) -> Result<serde_json::Value> {
    let response = http
        .post(format!("{API}/version_files"))
        .header("User-Agent", user_agent)
        .json(&json!({ "hashes": hashes, "algorithm": "sha1" }))
        .send()
        .await?;
    if !response.status().is_success() {
        return Err(AppError::new(
            "modrinth",
            format!("Modrinth вернул HTTP {}", response.status()),
        ));
    }
    Ok(response.json().await?)
}

pub async fn project_versions_raw(
    http: &reqwest::Client,
    user_agent: &str,
    project_id: &str,
    game_version: &str,
    loader: Option<&str>,
) -> Result<Vec<serde_json::Value>> {
    let mut request = http
        .get(format!("{API}/project/{project_id}/version"))
        .header("User-Agent", user_agent);
    if !game_version.is_empty() {
        request = request.query(&[("game_versions", json!([game_version]).to_string())]);
    }
    if let Some(loader) = loader.filter(|l| !l.is_empty() && *l != "vanilla") {
        request = request.query(&[("loaders", json!([loader]).to_string())]);
    }
    let response = request.send().await?;
    if !response.status().is_success() {
        return Err(AppError::new(
            "modrinth",
            format!("Не удалось получить версии (HTTP {})", response.status()),
        ));
    }
    let mut values: Vec<serde_json::Value> = response.json().await?;
    values.sort_by(|a, b| {
        let left = a["date_published"].as_str().unwrap_or_default();
        let right = b["date_published"].as_str().unwrap_or_default();
        right.cmp(left)
    });
    Ok(values)
}

pub async fn latest_by_hashes(
    http: &reqwest::Client,
    user_agent: &str,
    hashes: &[String],
    game_version: &str,
    loader: Option<&str>,
) -> Result<serde_json::Value> {
    let mut payload = json!({
        "hashes": hashes,
        "algorithm": "sha1",
        "game_versions": [game_version]
    });
    if let Some(loader) = loader.filter(|l| !l.is_empty() && *l != "vanilla") {
        payload["loaders"] = json!([loader]);
    }
    let response = http
        .post(format!("{API}/version_files/update"))
        .header("User-Agent", user_agent)
        .json(&payload)
        .send()
        .await?;
    if !response.status().is_success() {
        return Err(AppError::new(
            "modrinth",
            format!("Проверка обновлений вернула HTTP {}", response.status()),
        ));
    }
    Ok(response.json().await?)
}

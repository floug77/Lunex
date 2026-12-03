
use crate::error::{AppError, Result};
use futures::stream::{self, StreamExt};
use serde::Serialize;
use sha1::{Digest, Sha1};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use tauri::{AppHandle, Emitter};
use tokio::io::AsyncWriteExt;
use tokio_util::sync::CancellationToken;

#[derive(Debug, Clone)]
pub struct DownloadFile {
    pub url: String,
    pub dest: PathBuf,
    pub sha1: Option<String>,
    pub size: Option<u64>,
    pub label: Option<String>,
}

impl DownloadFile {
    pub fn new(url: impl Into<String>, dest: PathBuf) -> Self {
        Self {
            url: url.into(),
            dest,
            sha1: None,
            size: None,
            label: None,
        }
    }

    pub fn with_sha1(mut self, sha1: impl Into<String>) -> Self {
        self.sha1 = Some(sha1.into().to_lowercase());
        self
    }

    pub fn with_size(mut self, size: u64) -> Self {
        self.size = Some(size);
        self
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DownloadProgress {
    pub job_id: String,
    pub label: String,
    pub completed_files: u64,
    pub total_files: u64,
    pub bytes_done: u64,
    pub bytes_total: u64,
    pub speed_bps: u64,
    pub current: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DownloadFinished {
    pub job_id: String,
    pub label: String,
    pub success: bool,
    pub cancelled: bool,
    pub message: Option<String>,
}

struct Job {
    cancel: CancellationToken,
    label: String,
}

#[derive(Default)]
pub struct DownloadManager {
    jobs: Mutex<HashMap<String, Job>>,
    counter: AtomicU64,
    pub active_jobs: AtomicUsize,
}

impl DownloadManager {
    pub fn new() -> Self {
        Self::default()
    }

    fn start(&self, label: &str) -> (String, CancellationToken) {
        let id = format!("dl-{}", self.counter.fetch_add(1, Ordering::SeqCst) + 1);
        let token = CancellationToken::new();
        if let Ok(mut jobs) = self.jobs.lock() {
            jobs.insert(
                id.clone(),
                Job {
                    cancel: token.clone(),
                    label: label.to_string(),
                },
            );
        }
        self.active_jobs.fetch_add(1, Ordering::SeqCst);
        (id, token)
    }

    fn finish(&self, id: &str) {
        if let Ok(mut jobs) = self.jobs.lock() {
            jobs.remove(id);
        }
        self.active_jobs.fetch_sub(1, Ordering::SeqCst);
    }

    pub fn cancel_all(&self) {
        if let Ok(jobs) = self.jobs.lock() {
            for job in jobs.values() {
                job.cancel.cancel();
            }
        }
    }

    pub fn cancel(&self, id: &str) {
        if let Ok(jobs) = self.jobs.lock() {
            if let Some(job) = jobs.get(id) {
                job.cancel.cancel();
            }
        }
    }

    pub fn is_busy(&self) -> bool {
        self.active_jobs.load(Ordering::SeqCst) > 0
    }

    pub fn active_labels(&self) -> Vec<String> {
        self.jobs
            .lock()
            .map(|jobs| jobs.values().map(|j| j.label.clone()).collect())
            .unwrap_or_default()
    }
}

struct SharedProgress {
    job_id: String,
    label: String,
    completed: AtomicU64,
    total: AtomicU64,
    bytes_done: AtomicU64,
    bytes_total: AtomicU64,
    current: Mutex<Vec<String>>,
}

pub fn sha1_file(path: &Path) -> Result<String> {
    use std::io::Read;
    let mut file = std::fs::File::open(path)?;
    let mut hasher = Sha1::new();
    let mut buffer = vec![0u8; 128 * 1024];
    loop {
        let read = file.read(&mut buffer)?;
        if read == 0 {
            break;
        }
        hasher.update(&buffer[..read]);
    }
    Ok(hex::encode(hasher.finalize()))
}

pub fn sha1_bytes(bytes: &[u8]) -> String {
    let mut hasher = Sha1::new();
    hasher.update(bytes);
    hex::encode(hasher.finalize())
}

pub fn file_matches(path: &Path, expected: Option<&str>) -> bool {
    if !path.is_file() {
        return false;
    }
    match expected {
        None => true,
        Some(hash) => sha1_file(path)
            .map(|actual| actual.eq_ignore_ascii_case(hash))
            .unwrap_or(false),
    }
}

#[allow(clippy::too_many_arguments)]
pub async fn download_many(
    app: &AppHandle,
    http: &reqwest::Client,
    manager: &DownloadManager,
    files: Vec<DownloadFile>,
    concurrency: usize,
    speed_limit_kbps: u32,
    label: &str,
) -> Result<()> {
    if files.is_empty() {
        return Ok(());
    }
    let (job_id, cancel) = manager.start(label);
    let total_files = files.len() as u64;
    let known_bytes: u64 = files.iter().filter_map(|f| f.size).sum();
    let progress = Arc::new(SharedProgress {
        job_id: job_id.clone(),
        label: label.to_string(),
        completed: AtomicU64::new(0),
        total: AtomicU64::new(total_files),
        bytes_done: AtomicU64::new(0),
        bytes_total: AtomicU64::new(known_bytes),
        current: Mutex::new(Vec::new()),
    });

    let ticker = spawn_progress_ticker(app.clone(), progress.clone(), cancel.clone());

    let concurrency = concurrency.clamp(1, 64);
    let per_file_limit = if speed_limit_kbps > 0 {
        ((speed_limit_kbps as u64 * 1024) / concurrency as u64).max(16 * 1024)
    } else {
        0
    };

    let results: Vec<Result<()>> = stream::iter(files.into_iter().map(|file| {
        let http = http.clone();
        let progress = progress.clone();
        let cancel = cancel.clone();
        async move { download_one(&http, file, &progress, &cancel, per_file_limit).await }
    }))
    .buffer_unordered(concurrency)
    .collect()
    .await;

    let mut first_error: Option<AppError> = None;
    for result in results {
        if let Err(error) = result {
            if error.is_cancelled() {
                first_error = Some(error);
                break;
            }
            if first_error.is_none() {
                first_error = Some(error);
            }
        }
    }

    ticker.abort();
    manager.finish(&job_id);

    let cancelled = cancel.is_cancelled();
    let success = first_error.is_none() && !cancelled;
    let message = first_error.as_ref().map(|e| e.log_line());

    if success {
        let _ = app.emit(
            "download:progress",
            DownloadProgress {
                job_id: job_id.clone(),
                label: label.to_string(),
                completed_files: total_files,
                total_files,
                bytes_done: progress.bytes_done.load(Ordering::Relaxed),
                bytes_total: progress
                    .bytes_total
                    .load(Ordering::Relaxed)
                    .max(progress.bytes_done.load(Ordering::Relaxed)),
                speed_bps: 0,
                current: Vec::new(),
            },
        );
    }

    let _ = app.emit(
        "download:finished",
        DownloadFinished {
            job_id,
            label: label.to_string(),
            success,
            cancelled,
            message: message.clone(),
        },
    );

    if cancelled {
        return Err(AppError::cancelled_at());
    }
    if let Some(error) = first_error {
        return Err(error);
    }
    Ok(())
}

fn spawn_progress_ticker(
    app: AppHandle,
    progress: Arc<SharedProgress>,
    cancel: CancellationToken,
) -> tokio::task::JoinHandle<()> {
    tokio::spawn(async move {
        let mut last_bytes = 0u64;
        let mut last_time = std::time::Instant::now();
        loop {
            tokio::time::sleep(std::time::Duration::from_millis(300)).await;
            if cancel.is_cancelled() {
                let current = progress.current.lock().map(|c| c.clone()).unwrap_or_default();
                let _ = app.emit(
                    "download:progress",
                    DownloadProgress {
                        job_id: progress.job_id.clone(),
                        label: progress.label.clone(),
                        completed_files: progress.completed.load(Ordering::Relaxed),
                        total_files: progress.total.load(Ordering::Relaxed),
                        bytes_done: progress.bytes_done.load(Ordering::Relaxed),
                        bytes_total: progress.bytes_total.load(Ordering::Relaxed),
                        speed_bps: 0,
                        current,
                    },
                );
                break;
            }
            let bytes = progress.bytes_done.load(Ordering::Relaxed);
            let elapsed = last_time.elapsed().as_secs_f64().max(0.001);
            let speed = ((bytes.saturating_sub(last_bytes)) as f64 / elapsed) as u64;
            last_bytes = bytes;
            last_time = std::time::Instant::now();
            let current = progress.current.lock().map(|c| c.clone()).unwrap_or_default();
            let _ = app.emit(
                "download:progress",
                DownloadProgress {
                    job_id: progress.job_id.clone(),
                    label: progress.label.clone(),
                    completed_files: progress.completed.load(Ordering::Relaxed),
                    total_files: progress.total.load(Ordering::Relaxed),
                    bytes_done: bytes,
                    bytes_total: progress
                        .bytes_total
                        .load(Ordering::Relaxed)
                        .max(bytes),
                    speed_bps: speed,
                    current,
                },
            );
        }
    })
}

async fn download_one(
    http: &reqwest::Client,
    file: DownloadFile,
    progress: &Arc<SharedProgress>,
    cancel: &CancellationToken,
    speed_limit_bps: u64,
) -> Result<()> {
    if cancel.is_cancelled() {
        return Err(AppError::cancelled());
    }

    if file_matches(&file.dest, file.sha1.as_deref()) {
        let size = std::fs::metadata(&file.dest).map(|m| m.len()).unwrap_or(0);
        progress.bytes_done.fetch_add(size, Ordering::Relaxed);
        progress.completed.fetch_add(1, Ordering::Relaxed);
        return Ok(());
    }

    if let Some(parent) = file.dest.parent() {
        tokio::fs::create_dir_all(parent).await?;
    }

    let display = file
        .label
        .clone()
        .unwrap_or_else(|| {
            file.dest
                .file_name()
                .map(|n| n.to_string_lossy().to_string())
                .unwrap_or_else(|| file.url.clone())
        });
    if let Ok(mut current) = progress.current.lock() {
        current.push(display.clone());
        if current.len() > 6 {
            current.remove(0);
        }
    }

    let mut last_error = AppError::msg("Неизвестная ошибка загрузки");
    for attempt in 0..3 {
        if cancel.is_cancelled() {
            return Err(AppError::cancelled());
        }
        match download_once(http, &file, progress, cancel, speed_limit_bps, &display).await {
            Ok(()) => {
                progress.completed.fetch_add(1, Ordering::Relaxed);
                if let Ok(mut current) = progress.current.lock() {
                    current.retain(|item| item != &display);
                }
                return Ok(());
            }
            Err(error) if error.is_cancelled() => return Err(error),
            Err(error) => {
                last_error = error;
                tracing::warn!(
                    "Загрузка {} не удалась (попытка {}): {}",
                    file.url,
                    attempt + 1,
                    last_error.log_line()
                );
                let _ = tokio::fs::remove_file(&file.dest).await;
                if attempt < 2 {
                    tokio::time::sleep(std::time::Duration::from_millis(400 * (attempt as u64 + 1)))
                        .await;
                }
            }
        }
    }
    Err(AppError::new(
        "download_failed",
        format!("Не удалось скачать {}: {}", display, last_error.message),
    ))
}

async fn download_once(
    http: &reqwest::Client,
    file: &DownloadFile,
    progress: &Arc<SharedProgress>,
    cancel: &CancellationToken,
    speed_limit_bps: u64,
    display: &str,
) -> Result<()> {
    let response = http
        .get(&file.url)
        .send()
        .await
        .map_err(|e| AppError::http(format!("Запрос {display}"), e))?;
    if !response.status().is_success() {
        return Err(AppError::new(
            "http_status",
            format!("Сервер вернул {} для {}", response.status(), display),
        ));
    }

    let content_length = response.content_length().or(file.size).unwrap_or(0);
    if content_length > 0 && file.size.is_none() {
        progress.bytes_total.fetch_add(content_length, Ordering::Relaxed);
    }

    let part_path = {
        let mut name = file.dest.file_name().map(|n| n.to_os_string()).unwrap_or_default();
        name.push(".part");
        file.dest.with_file_name(name)
    };
    let mut out = tokio::fs::File::create(&part_path).await?;
    let mut hasher = Sha1::new();
    let mut stream = response.bytes_stream();
    let started = std::time::Instant::now();
    let mut written: u64 = 0;

    while let Some(chunk) = stream.next().await {
        if cancel.is_cancelled() {
            drop(out);
            let _ = tokio::fs::remove_file(&part_path).await;
            return Err(AppError::cancelled());
        }
        let chunk = chunk.map_err(|e| AppError::http(format!("Чтение {display}"), e))?;
        hasher.update(&chunk);
        out.write_all(&chunk).await?;
        written += chunk.len() as u64;
        progress.bytes_done.fetch_add(chunk.len() as u64, Ordering::Relaxed);

        if speed_limit_bps > 0 {
            let expected = written as f64 / speed_limit_bps as f64;
            let actual = started.elapsed().as_secs_f64();
            if expected > actual {
                let delay = expected - actual;
                if delay > 0.005 {
                    tokio::time::sleep(std::time::Duration::from_secs_f64(delay.min(1.0))).await;
                }
            }
        }
    }
    out.flush().await?;
    drop(out);

    if let Some(expected) = &file.sha1 {
        let actual = hex::encode(hasher.finalize());
        if !actual.eq_ignore_ascii_case(expected) {
            let _ = tokio::fs::remove_file(&part_path).await;
            return Err(AppError::new(
                "sha1_mismatch",
                format!("Файл {display} повреждён (SHA1 не совпадает)"),
            ));
        }
    }

    if tokio::fs::try_exists(&file.dest).await.unwrap_or(false) {
        let _ = tokio::fs::remove_file(&file.dest).await;
    }
    tokio::fs::rename(&part_path, &file.dest)
        .await
        .map_err(|e| AppError::io(format!("Не удалось сохранить {}", display), e))?;
    Ok(())
}

pub async fn download_simple(
    http: &reqwest::Client,
    url: &str,
    dest: &Path,
    expected_sha1: Option<&str>,
    cancel: &CancellationToken,
) -> Result<()> {
    if file_matches(dest, expected_sha1) {
        return Ok(());
    }
    if let Some(parent) = dest.parent() {
        tokio::fs::create_dir_all(parent).await?;
    }
    let response = http.get(url).send().await?;
    if !response.status().is_success() {
        return Err(AppError::new(
            "http_status",
            format!("Сервер вернул {} для {}", response.status(), url),
        ));
    }
    let bytes = response.bytes().await?;
    if cancel.is_cancelled() {
        return Err(AppError::cancelled());
    }
    if let Some(expected) = expected_sha1 {
        let actual = sha1_bytes(&bytes);
        if !actual.eq_ignore_ascii_case(expected) {
            return Err(AppError::new(
                "sha1_mismatch",
                format!("Файл {} повреждён", dest.display()),
            ));
        }
    }
    tokio::fs::write(dest, &bytes).await?;
    Ok(())
}

pub fn cleanup_parts(dir: &Path) -> Result<u64> {
    let mut removed = 0u64;
    if !dir.exists() {
        return Ok(0);
    }
    for entry in walkdir(dir) {
        if entry.extension().map(|e| e.to_string_lossy().ends_with("part")).unwrap_or(false) {
            if std::fs::remove_file(&entry).is_ok() {
                removed += 1;
            }
        }
    }
    Ok(removed)
}

fn walkdir(dir: &Path) -> Vec<PathBuf> {
    let mut result = Vec::new();
    let mut stack = vec![dir.to_path_buf()];
    while let Some(current) = stack.pop() {
        let Ok(entries) = std::fs::read_dir(&current) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                stack.push(path);
            } else {
                result.push(path);
            }
        }
    }
    result
}

#[derive(Debug, Default)]
pub struct CancelFlag(pub AtomicBool);

impl CancelFlag {
    pub fn is_set(&self) -> bool {
        self.0.load(Ordering::SeqCst)
    }
    pub fn set(&self) {
        self.0.store(true, Ordering::SeqCst);
    }
    pub fn reset(&self) {
        self.0.store(false, Ordering::SeqCst);
    }
}

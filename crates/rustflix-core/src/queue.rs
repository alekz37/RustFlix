use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::thread;
use std::time::{Duration, Instant, SystemTime};

use chrono::Local;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::error::Result;
use crate::models::video::Video;

#[derive(Debug, Clone, Serialize, Deserialize)]
struct QueueFile {
    #[serde(default)]
    _generation: String,
    #[serde(default)]
    queue: Vec<serde_yaml::Value>,
}

struct LockGuard {
    lock_file: PathBuf,
    token: String,
}

impl Drop for LockGuard {
    fn drop(&mut self) {
        if let Ok(content) = fs::read_to_string(&self.lock_file) {
            if content == self.token {
                let _ = fs::remove_file(&self.lock_file);
            }
        }
    }
}

fn acquire_lock(queue_file: &Path, timeout: Duration) -> Option<LockGuard> {
    let lock_file = queue_file.with_extension("lock");
    let token = format!("{}:{}", std::process::id(), Uuid::new_v4().simple());
    let start = Instant::now();

    while start.elapsed() < timeout {
        match OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&lock_file)
        {
            Ok(mut f) => {
                let _ = f.write_all(token.as_bytes());
                return Some(LockGuard { lock_file, token });
            }
            Err(_) => {
                if let Ok(meta) = fs::metadata(&lock_file) {
                    if let Ok(modified) = meta.modified() {
                        if SystemTime::now()
                            .duration_since(modified)
                            .unwrap_or_default()
                            > Duration::from_secs(60)
                        {
                            let _ = fs::remove_file(&lock_file);
                            continue;
                        }
                    }
                }
                thread::sleep(Duration::from_millis(50));
            }
        }
    }
    None
}

/// Save queue atomically to YAML with optional cover/HDR10+ recovery copies.
pub fn save_queue(queue: &[Video], queue_file: &Path, recovery_root: Option<&Path>) -> Result<()> {
    if let Some(parent) = queue_file.parent() {
        if !parent.as_os_str().is_empty() {
            fs::create_dir_all(parent)?;
        }
    }

    let mut cloned: Vec<Video> = queue.to_vec();
    if let Some(root) = recovery_root {
        let covers_dir = root.join("covers");
        let extras_dir = root.join("queue_extras");
        let _ = fs::create_dir_all(&covers_dir);
        let _ = fs::create_dir_all(&extras_dir);

        for video in &mut cloned {
            if let Some(meta_str) = video
                .video_settings
                .video_encoder_settings
                .hdr10plus_metadata()
                .map(ToString::to_string)
            {
                let src = PathBuf::from(&meta_str);
                if src.exists() && !src.starts_with(&extras_dir) {
                    let dst = extras_dir.join(format!("{}_metadata.json", Uuid::new_v4().simple()));
                    if fs::copy(&src, &dst).is_ok() {
                        let dst_str = dst.to_string_lossy().to_string();
                        replace_in_commands(video, &meta_str, &dst_str);
                        video
                            .video_settings
                            .video_encoder_settings
                            .set_hdr10plus_metadata(dst_str);
                    }
                }
            }

            let mut updates: Vec<(String, String)> = Vec::new();
            for att in &mut video.attachment_tracks {
                if let Some(ref src) = att.file_path {
                    if src.exists() && !src.starts_with(&covers_dir) {
                        let name = src
                            .file_name()
                            .and_then(|n| n.to_str())
                            .unwrap_or("cover.jpg");
                        let dst = covers_dir.join(format!("{}_{name}", Uuid::new_v4().simple()));
                        if fs::copy(src, &dst).is_ok() {
                            updates.push((
                                src.to_string_lossy().to_string(),
                                dst.to_string_lossy().to_string(),
                            ));
                            att.file_path = Some(dst);
                        }
                    }
                }
            }
            for (old, new) in updates {
                replace_in_commands(video, &old, &new);
            }
        }
    }

    let _guard = acquire_lock(queue_file, Duration::from_secs(10));

    let items: Vec<serde_yaml::Value> = cloned
        .iter()
        .map(serde_yaml::to_value)
        .collect::<std::result::Result<Vec<_>, _>>()?;

    let payload = QueueFile {
        _generation: Uuid::new_v4().simple().to_string(),
        queue: items,
    };
    let yaml = serde_yaml::to_string(&payload)?;

    let parent = queue_file
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));
    let mut tmp = tempfile::NamedTempFile::new_in(parent)?;
    tmp.write_all(yaml.as_bytes())?;
    tmp.as_file().sync_all()?;
    tmp.persist(queue_file).map_err(|e| e.error)?;
    Ok(())
}

/// Load queue items from YAML, skipping corrupted entries while preserving a timestamped backup.
pub fn load_queue(queue_file: &Path) -> Result<(Vec<Video>, usize)> {
    if !queue_file.exists() {
        return Ok((Vec::new(), 0));
    }

    let content = fs::read_to_string(queue_file)?;
    if content.trim().is_empty() {
        return Ok((Vec::new(), 0));
    }

    let parsed: QueueFile = match serde_yaml::from_str(&content) {
        Ok(q) => q,
        Err(err) => {
            backup_corrupt_queue(queue_file);
            tracing::error!("Could not parse queue file: {err}");
            return Ok((Vec::new(), 1));
        }
    };

    let mut videos = Vec::new();
    let mut skipped = 0usize;
    for (idx, item) in parsed.queue.into_iter().enumerate() {
        match serde_yaml::from_value::<Video>(item) {
            Ok(v) => videos.push(v),
            Err(err) => {
                skipped += 1;
                tracing::warn!("Skipping corrupted queue item #{}: {err}", idx + 1);
            }
        }
    }

    if skipped > 0 {
        backup_corrupt_queue(queue_file);
    }

    Ok((videos, skipped))
}

fn backup_corrupt_queue(queue_file: &Path) {
    let ts = Local::now().format("%Y%m%d_%H%M%S");
    let parent = queue_file.parent().unwrap_or_else(|| Path::new("."));
    let backup = parent.join(format!("queue_error_{ts}.yaml"));
    let _ = fs::copy(queue_file, backup);
}

fn replace_in_commands(video: &mut Video, old: &str, new: &str) {
    for cmd in &mut video.video_settings.conversion_commands {
        for arg in &mut cmd.args {
            if arg.contains(old) {
                *arg = arg.replace(old, new);
            }
        }
    }
}

enum AsyncSaveMsg {
    Save(Vec<Video>),
    Shutdown,
}

/// Background worker that coalesces rapid queue saves and flushes cleanly on shutdown,
/// mirroring FastFlix's `shutdown_async_saver`.
pub struct AsyncQueueSaver {
    tx: Option<std::sync::mpsc::Sender<AsyncSaveMsg>>,
    handle: Option<thread::JoinHandle<()>>,
}

impl AsyncQueueSaver {
    pub fn spawn(queue_file: PathBuf, recovery_root: Option<PathBuf>) -> Self {
        let (tx, rx) = std::sync::mpsc::channel::<AsyncSaveMsg>();
        let handle = thread::Builder::new()
            .name("rustflix-queue-saver".to_string())
            .spawn(move || {
                while let Ok(msg) = rx.recv() {
                    match msg {
                        AsyncSaveMsg::Save(mut latest) => {
                            let mut should_stop = false;
                            while let Ok(next) = rx.try_recv() {
                                match next {
                                    AsyncSaveMsg::Save(newer) => latest = newer,
                                    AsyncSaveMsg::Shutdown => {
                                        should_stop = true;
                                        break;
                                    }
                                }
                            }
                            if let Err(e) = save_queue(&latest, &queue_file, recovery_root.as_deref()) {
                                tracing::error!("Async queue save failed: {e}");
                            }
                            if should_stop {
                                break;
                            }
                        }
                        AsyncSaveMsg::Shutdown => break,
                    }
                }
            })
            .ok();
        Self {
            tx: Some(tx),
            handle,
        }
    }

    pub fn enqueue(&self, queue: Vec<Video>) {
        if let Some(ref tx) = self.tx {
            let _ = tx.send(AsyncSaveMsg::Save(queue));
        }
    }

    pub fn shutdown(&mut self) {
        if let Some(tx) = self.tx.take() {
            let _ = tx.send(AsyncSaveMsg::Shutdown);
        }
        if let Some(handle) = self.handle.take() {
            let _ = handle.join();
        }
    }
}

impl Drop for AsyncQueueSaver {
    fn drop(&mut self) {
        self.shutdown();
    }
}

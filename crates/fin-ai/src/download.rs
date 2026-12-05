//! Resumable, verified model download (TECHNICAL_PLAN section 5).
//!
//! Writes to `<file>.partial`, resumes with an HTTP range request, checks the
//! SHA-256 of the finished file, and only then renames it into place, so a
//! half-downloaded or corrupted model is never loaded.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use crate::{Error, Result};
use futures_util::StreamExt;
use sha2::{Digest, Sha256};
use tokio::io::AsyncWriteExt;

use crate::catalog::ModelEntry;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Progress {
    pub downloaded: u64,
    /// Total size in bytes if the server told us, else the catalog's estimate.
    pub total: u64,
}

/// How long to wait to connect to the server.
const CONNECT_TIMEOUT: Duration = Duration::from_secs(30);
/// How long the server may send nothing before the download gives up (the partial is kept, so
/// the next start resumes).
pub const IDLE_TIMEOUT: Duration = Duration::from_secs(60);
/// How often the cancel flag is checked while waiting for the server.
const CANCEL_POLL: Duration = Duration::from_millis(100);

/// The most bytes accepted for a model of `size_bytes`: the catalog's size plus a margin, so a
/// server that sends far more than the model cannot fill the disk.
fn max_bytes(size_bytes: u64) -> u64 {
    size_bytes + size_bytes / 20 + 1_000_000
}

fn net(e: impl std::fmt::Display) -> Error {
    Error::Other(format!("download failed: {e}"))
}

/// Streaming SHA-256 of a file, as lowercase hex.
pub async fn sha256_file(path: &Path) -> Result<String> {
    use tokio::io::AsyncReadExt;
    let mut f = tokio::fs::File::open(path).await?;
    let mut hasher = Sha256::new();
    let mut buf = vec![0u8; 1 << 20];
    loop {
        let n = f.read(&mut buf).await?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }
    Ok(hex(&hasher.finalize()))
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

/// Download `entry` into `dir` and return the verified file path.
///
/// `cancel` is checked between chunks and while waiting for the server; cancelling keeps the
/// partial file so the next call resumes. A server that sends nothing for [`IDLE_TIMEOUT`] is
/// given up on, and one that sends far more than the model's size is cut off. Returns
/// immediately if a verified copy already exists.
pub async fn download(
    entry: &ModelEntry,
    dir: &Path,
    cancel: &AtomicBool,
    on_progress: impl FnMut(Progress),
) -> Result<PathBuf> {
    download_with(entry, dir, cancel, IDLE_TIMEOUT, on_progress).await
}

/// The next chunk of `stream`, waiting at most `idle` and noticing `cancel` meanwhile.
async fn next_chunk<S>(
    stream: &mut S,
    cancel: &AtomicBool,
    idle: Duration,
) -> Result<Option<S::Item>>
where
    S: futures_util::Stream + Unpin,
{
    let started = tokio::time::Instant::now();
    loop {
        if cancel.load(Ordering::Relaxed) {
            return Err(Error::Cancelled);
        }
        let left = idle.saturating_sub(started.elapsed());
        if left.is_zero() {
            return Err(net(format!(
                "the server stopped sending for {} seconds",
                idle.as_secs_f32().round()
            )));
        }
        if let Ok(item) = tokio::time::timeout(left.min(CANCEL_POLL), stream.next()).await {
            return Ok(item);
        }
    }
}

pub(crate) async fn download_with(
    entry: &ModelEntry,
    dir: &Path,
    cancel: &AtomicBool,
    idle: Duration,
    mut on_progress: impl FnMut(Progress),
) -> Result<PathBuf> {
    let (Some(url), Some(want)) = (entry.url.as_deref(), entry.sha256.as_deref()) else {
        return Err(Error::Invalid(format!(
            "model {} is not published yet",
            entry.id
        )));
    };
    let want = want.to_ascii_lowercase();
    tokio::fs::create_dir_all(dir).await?;
    let final_path = dir.join(&entry.file);
    if final_path.exists() {
        if sha256_file(&final_path).await? == want {
            return Ok(final_path);
        }
        tokio::fs::remove_file(&final_path).await?; // damaged: fetch again
    }
    let partial = dir.join(format!("{}.partial", entry.file));
    let client = reqwest::Client::builder()
        .connect_timeout(CONNECT_TIMEOUT)
        .build()
        .map_err(net)?;
    let limit = max_bytes(entry.size_bytes);

    // At most one restart from zero: a server that ignores Range, or a stale partial.
    for attempt in 0..2 {
        let offset = match tokio::fs::metadata(&partial).await {
            Ok(m) if attempt == 0 => m.len(),
            _ => 0,
        };
        let mut req = client.get(url);
        if offset > 0 {
            req = req.header(reqwest::header::RANGE, format!("bytes={offset}-"));
        }
        // The partial file exists from the first request on, so a pause before any bytes
        // arrive still leaves a download to resume or cancel.
        tokio::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(&partial)
            .await?;
        let resp = tokio::select! {
            r = tokio::time::timeout(idle, req.send()) => r
                .map_err(|_| net("the server did not answer"))?
                .map_err(net)?,
            _ = async {
                while !cancel.load(Ordering::Relaxed) {
                    tokio::time::sleep(CANCEL_POLL).await;
                }
            } => return Err(Error::Cancelled),
        };
        let status = resp.status();

        if status == reqwest::StatusCode::RANGE_NOT_SATISFIABLE {
            // The partial is already the whole file, or longer than it. Let the hash decide.
            if sha256_file(&partial).await? == want {
                tokio::fs::rename(&partial, &final_path).await?;
                return Ok(final_path);
            }
            tokio::fs::remove_file(&partial).await?;
            continue;
        }
        if !status.is_success() {
            return Err(net(format!("server answered {status}")));
        }
        let resumed = status == reqwest::StatusCode::PARTIAL_CONTENT && offset > 0;
        let start = if resumed { offset } else { 0 };
        let total = resp
            .content_length()
            .map_or(entry.size_bytes, |n| n + start);

        let mut file = if resumed {
            tokio::fs::OpenOptions::new()
                .append(true)
                .open(&partial)
                .await?
        } else {
            tokio::fs::File::create(&partial).await?
        };
        let mut downloaded = start;
        let mut stream = resp.bytes_stream();
        loop {
            let chunk = match next_chunk(&mut stream, cancel, idle).await {
                Ok(Some(chunk)) => chunk,
                Ok(None) => break,
                Err(e) => {
                    file.flush().await?;
                    return Err(e);
                }
            };
            let chunk = match chunk {
                Ok(c) => c,
                Err(e) => {
                    file.flush().await?;
                    return Err(net(e));
                }
            };
            if downloaded + chunk.len() as u64 > limit {
                drop(file);
                tokio::fs::remove_file(&partial).await?;
                return Err(Error::Invalid(format!(
                    "{}: the download is larger than expected, so it was stopped",
                    entry.file
                )));
            }
            file.write_all(&chunk).await?;
            downloaded += chunk.len() as u64;
            on_progress(Progress {
                downloaded,
                total: total.max(downloaded),
            });
        }
        file.flush().await?;
        drop(file);

        if sha256_file(&partial).await? == want {
            tokio::fs::rename(&partial, &final_path).await?;
            return Ok(final_path);
        }
        tokio::fs::remove_file(&partial).await?;
        if resumed {
            continue; // the resumed bytes may have been stale; retry once from zero
        }
        return Err(Error::Invalid(format!(
            "{}: checksum does not match, file discarded",
            entry.file
        )));
    }
    Err(Error::Invalid(format!(
        "{}: checksum does not match, file discarded",
        entry.file
    )))
}

#[cfg(test)]
mod tests;

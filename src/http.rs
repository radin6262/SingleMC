use std::collections::VecDeque;
use std::fs;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Mutex;
use std::time::Duration;

pub fn client() -> Result<reqwest::blocking::Client, String> {
    reqwest::blocking::Client::builder()
        .user_agent("SingleMC/0.1")
        .connect_timeout(Duration::from_secs(20))
        .timeout(Duration::from_secs(1800))
        .build()
        .map_err(|e| format!("HTTP client error: {e}"))
}

pub fn fetch_text(client: &reqwest::blocking::Client, url: &str) -> Result<String, String> {
    let resp = client
        .get(url)
        .send()
        .map_err(|e| format!("GET {url} failed: {e}"))?;
    if !resp.status().is_success() {
        return Err(format!("GET {url} failed: HTTP {}", resp.status()));
    }
    resp.text().map_err(|e| format!("GET {url} failed: {e}"))
}

pub fn sha1_hex(data: &[u8]) -> String {
    use sha1::{Digest, Sha1};
    let mut h = Sha1::new();
    h.update(data);
    h.finalize().iter().map(|b| format!("{b:02x}")).collect()
}

pub fn file_sha1(path: &Path) -> Result<String, String> {
    use sha1::{Digest, Sha1};
    let mut f = fs::File::open(path).map_err(|e| e.to_string())?;
    let mut h = Sha1::new();
    let mut buf = [0u8; 65536];
    loop {
        let n = f.read(&mut buf).map_err(|e| e.to_string())?;
        if n == 0 {
            break;
        }
        h.update(&buf[..n]);
    }
    Ok(h.finalize().iter().map(|b| format!("{b:02x}")).collect())
}

#[derive(Clone, Debug)]
pub struct Job {
    pub url: String,
    pub dest: PathBuf,
    pub sha1: Option<String>,
}

pub fn is_valid(dest: &Path, sha1: Option<&str>) -> bool {
    if !dest.is_file() {
        return false;
    }
    match sha1 {
        Some(h) => file_sha1(dest).map(|x| x.eq_ignore_ascii_case(h)).unwrap_or(false),
        None => true,
    }
}

pub fn download_one(client: &reqwest::blocking::Client, job: &Job) -> Result<(), String> {
    if is_valid(&job.dest, job.sha1.as_deref()) {
        return Ok(());
    }
    let resp = client
        .get(&job.url)
        .send()
        .map_err(|e| format!("Download failed ({}): {e}", job.url))?;
    if !resp.status().is_success() {
        return Err(format!("Download failed ({}): HTTP {}", job.url, resp.status()));
    }
    let bytes = resp
        .bytes()
        .map_err(|e| format!("Download failed ({}): {e}", job.url))?;
    if let Some(h) = &job.sha1 {
        let got = sha1_hex(&bytes);
        if !got.eq_ignore_ascii_case(h) {
            return Err(format!("Checksum mismatch for {}", job.dest.display()));
        }
    }
    if let Some(p) = job.dest.parent() {
        fs::create_dir_all(p).map_err(|e| e.to_string())?;
    }
    fs::write(&job.dest, &bytes).map_err(|e| format!("Write failed ({}): {e}", job.dest.display()))
}

/// Download one file and report progress as (downloaded bytes, total bytes).
/// The file is written to a `.part` file first, then renamed after the checksum passes.
pub fn download_one_progress(
    client: &reqwest::blocking::Client,
    job: &Job,
    progress: &mut dyn FnMut(u64, Option<u64>),
) -> Result<(), String> {
    if is_valid(&job.dest, job.sha1.as_deref()) {
        let size = fs::metadata(&job.dest).map(|m| m.len()).unwrap_or(0);
        progress(size, Some(size));
        return Ok(());
    }
    let mut resp = client
        .get(&job.url)
        .send()
        .map_err(|e| format!("Download failed ({}): {e}", job.url))?;
    if !resp.status().is_success() {
        return Err(format!("Download failed ({}): HTTP {}", job.url, resp.status()));
    }
    let total = resp.content_length();
    if let Some(p) = job.dest.parent() {
        fs::create_dir_all(p).map_err(|e| e.to_string())?;
    }
    let part = job.dest.with_extension("part");
    let mut file = fs::File::create(&part).map_err(|e| format!("Write failed ({}): {e}", part.display()))?;
    let mut hasher = <sha1::Sha1 as sha1::Digest>::new();
    let mut done: u64 = 0;
    let mut buf = [0u8; 65536];
    loop {
        let n = resp
            .read(&mut buf)
            .map_err(|e| format!("Download failed ({}): {e}", job.url))?;
        if n == 0 {
            break;
        }
        file.write_all(&buf[..n])
            .map_err(|e| format!("Write failed ({}): {e}", part.display()))?;
        sha1::Digest::update(&mut hasher, &buf[..n]);
        done += n as u64;
        progress(done, total);
    }
    drop(file);
    if let Some(h) = &job.sha1 {
        let got: String = sha1::Digest::finalize(hasher)
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect();
        if !got.eq_ignore_ascii_case(h) {
            let _ = fs::remove_file(&part);
            return Err(format!("Checksum mismatch for {}", job.dest.display()));
        }
    }
    fs::rename(&part, &job.dest)
        .map_err(|e| format!("Write failed ({}): {e}", job.dest.display()))
}

/// Download many files with a small thread pool. Existing valid files are skipped.
pub fn download_all(
    client: &reqwest::blocking::Client,
    jobs: &[Job],
    workers: usize,
    progress: &(dyn Fn(usize, usize) + Sync),
) -> Result<(), String> {
    let total = jobs.len();
    let pending: Vec<&Job> = jobs
        .iter()
        .filter(|j| !is_valid(&j.dest, j.sha1.as_deref()))
        .collect();
    let skipped = total - pending.len();
    if pending.is_empty() {
        progress(total, total);
        return Ok(());
    }
    let queue: Mutex<VecDeque<&Job>> = Mutex::new(pending.into_iter().collect());
    let error: Mutex<Option<String>> = Mutex::new(None);
    let done = AtomicUsize::new(skipped);
    let threads = workers.max(1).min(total.max(1));
    std::thread::scope(|s| {
        for _ in 0..threads {
            s.spawn(|| loop {
                if error.lock().map(|e| e.is_some()).unwrap_or(true) {
                    break;
                }
                let job = match queue.lock() {
                    Ok(mut q) => q.pop_front(),
                    Err(_) => None,
                };
                let Some(job) = job else { break };
                if let Err(e) = download_one(client, job) {
                    if let Ok(mut er) = error.lock() {
                        if er.is_none() {
                            *er = Some(e);
                        }
                    }
                    break;
                }
                let d = done.fetch_add(1, Ordering::SeqCst) + 1;
                progress(d, total);
            });
        }
    });
    match error.into_inner() {
        Ok(Some(e)) => Err(e),
        _ => Ok(()),
    }
}

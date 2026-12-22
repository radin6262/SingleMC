use serde::Deserialize;
use std::collections::HashMap;
use std::fs;
use std::io::Read;
use std::path::{Component, Path, PathBuf};
use std::sync::mpsc::Sender;

use crate::app::Event;
use crate::http;
use crate::mojang;

#[derive(Clone, Debug, Default, Deserialize)]
pub struct PackEnv {
    #[serde(default)]
    pub client: String,
    #[serde(default)]
    pub server: String,
}

#[derive(Clone, Debug, Default, Deserialize)]
pub struct PackFile {
    #[serde(default)]
    pub path: String,
    #[serde(default)]
    pub hashes: HashMap<String, String>,
    #[serde(default)]
    pub downloads: Vec<String>,
    #[serde(default)]
    pub env: Option<PackEnv>,
}

#[derive(Clone, Debug, Default, Deserialize)]
pub struct PackIndex {
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub version_id: String,
    #[serde(default)]
    pub files: Vec<PackFile>,
    #[serde(default)]
    pub dependencies: HashMap<String, String>,
}

/// Read `modrinth.index.json` from a `.mrpack` zip file.
pub fn read_index(path: &Path) -> Result<PackIndex, String> {
    let file = fs::File::open(path).map_err(|e| format!("Cannot open modpack: {e}"))?;
    let mut zip = zip::ZipArchive::new(file)
        .map_err(|e| format!("This file is not a valid modpack: {e}"))?;
    let mut entry = zip
        .by_name("modrinth.index.json")
        .map_err(|_| "This file is not a Modrinth modpack (.mrpack).".to_string())?;
    let mut text = String::new();
    entry
        .read_to_string(&mut text)
        .map_err(|e| format!("Cannot read modpack index: {e}"))?;
    serde_json::from_str(&text).map_err(|e| format!("Bad modpack index: {e}"))
}

/// A relative path that stays inside the instance folder.
fn safe_rel_path(raw: &str) -> Option<PathBuf> {
    let p = Path::new(raw);
    if p.is_absolute() {
        return None;
    }
    let mut out = PathBuf::new();
    for c in p.components() {
        match c {
            Component::Normal(part) => out.push(part),
            Component::CurDir => {}
            _ => return None,
        }
    }
    if out.as_os_str().is_empty() {
        None
    } else {
        Some(out)
    }
}

/// Download the files listed in the modpack index into the game folder.
/// Files marked as unsupported on the client are skipped.
pub fn install_files(
    client: &reqwest::blocking::Client,
    index: &PackIndex,
    game_dir: &Path,
    tx: &Sender<Event>,
    key: &str,
    base: f32,
    span: f32,
) -> Result<(), String> {
    let mut jobs: Vec<http::Job> = Vec::new();
    for f in &index.files {
        if f
            .env
            .as_ref()
            .map(|e| e.client == "unsupported")
            .unwrap_or(false)
        {
            continue;
        }
        let Some(url) = f.downloads.first() else {
            continue;
        };
        let Some(rel) = safe_rel_path(&f.path) else {
            continue;
        };
        jobs.push(http::Job {
            url: url.clone(),
            dest: game_dir.join(rel),
            sha1: f.hashes.get("sha1").cloned(),
        });
    }
    if jobs.is_empty() {
        mojang::progress(tx, key, "No modpack files to download", base + span);
        return Ok(());
    }
    let total = jobs.len();
    mojang::progress(tx, key, &format!("Downloading modpack files (0/{total})"), base);
    let res = http::download_all(client, &jobs, 6, &|done, total| {
        mojang::progress(
            tx,
            key,
            &format!("Downloading modpack files ({done}/{total})"),
            base + span * (done as f32 / total.max(1) as f32),
        );
    });
    res
}

/// Copy `overrides/` and `client-overrides/` from the pack into the game folder.
pub fn extract_overrides(
    archive: &Path,
    game_dir: &Path,
    tx: &Sender<Event>,
    key: &str,
    base: f32,
    span: f32,
) -> Result<(), String> {
    let prefixes = vec!["overrides/".to_string(), "client-overrides/".to_string()];
    extract_overrides_from(archive, game_dir, &prefixes, tx, key, base, span)
}

/// Copy folders with the given prefixes from the pack zip into the game folder.
pub fn extract_overrides_from(
    archive: &Path,
    game_dir: &Path,
    prefixes: &[String],
    tx: &Sender<Event>,
    key: &str,
    base: f32,
    span: f32,
) -> Result<(), String> {
    let file = fs::File::open(archive).map_err(|e| format!("Cannot open modpack: {e}"))?;
    let mut zip = zip::ZipArchive::new(file)
        .map_err(|e| format!("This file is not a valid modpack: {e}"))?;
    let count = zip.len();
    for i in 0..count {
        if i % 25 == 0 {
            mojang::progress(
                tx,
                key,
                "Extracting modpack overrides",
                base + span * (i as f32 / count.max(1) as f32),
            );
        }
        let mut entry = zip.by_index(i).map_err(|e| e.to_string())?;
        if entry.is_dir() {
            continue;
        }
        let name = entry.name().replace('\\', "/");
        let mut rel: Option<&str> = None;
        for p in prefixes {
            if let Some(r) = name.strip_prefix(p.as_str()) {
                rel = Some(r);
                break;
            }
        }
        let Some(rel) = rel else {
            continue;
        };
        let Some(safe) = safe_rel_path(rel) else {
            continue;
        };
        let dest = game_dir.join(&safe);
        if let Some(parent) = dest.parent() {
            fs::create_dir_all(parent)
                .map_err(|e| format!("Cannot create {}: {e}", parent.display()))?;
        }
        let mut out = fs::File::create(&dest)
            .map_err(|e| format!("Cannot write {}: {e}", dest.display()))?;
        std::io::copy(&mut entry, &mut out)
            .map_err(|e| format!("Cannot write {}: {e}", dest.display()))?;
    }
    mojang::progress(tx, key, "Modpack overrides extracted", base + span);
    Ok(())
}

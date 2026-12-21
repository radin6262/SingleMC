#![allow(dead_code)]

use std::collections::HashMap;
use std::fs;
use std::path::Path;

use serde::Deserialize;

use crate::http::{self, Job};
use crate::instances::Instance;

pub const API: &str = "https://api.modrinth.com/v2";

#[derive(Clone, Debug, Default, Deserialize)]
pub struct SearchHit {
    pub project_id: String,
    #[serde(default)]
    pub slug: String,
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub author: String,
    #[serde(default)]
    pub categories: Vec<String>,
    #[serde(default)]
    pub downloads: u64,
    #[serde(default)]
    pub follows: u64,
    #[serde(default)]
    pub versions: Vec<String>,
    #[serde(default)]
    pub icon_url: String,
}

#[derive(Clone, Debug, Default, Deserialize)]
pub struct SearchResponse {
    #[serde(default)]
    pub hits: Vec<SearchHit>,
    #[serde(default)]
    pub total_hits: u64,
}

#[derive(Clone, Debug, Default, Deserialize)]
pub struct ModFile {
    #[serde(default)]
    pub url: String,
    #[serde(default)]
    pub filename: String,
    #[serde(default)]
    pub primary: bool,
    #[serde(default)]
    pub hashes: HashMap<String, String>,
}

#[derive(Clone, Debug, Default, Deserialize)]
pub struct ModDependency {
    #[serde(default)]
    pub version_id: Option<String>,
    #[serde(default)]
    pub project_id: Option<String>,
    #[serde(default)]
    pub dependency_type: String,
}

#[derive(Clone, Debug, Default, Deserialize)]
pub struct ModVersion {
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub project_id: String,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub version_number: String,
    #[serde(default)]
    pub version_type: String,
    #[serde(default)]
    pub game_versions: Vec<String>,
    #[serde(default)]
    pub loaders: Vec<String>,
    #[serde(default)]
    pub date_published: String,
    #[serde(default)]
    pub downloads: u64,
    #[serde(default)]
    pub files: Vec<ModFile>,
    #[serde(default)]
    pub dependencies: Vec<ModDependency>,
}

/// Modrinth loader name for an instance. None for Vanilla instances.
pub fn loader_for(inst: &Instance) -> Option<&'static str> {
    if inst.is_fabric() {
        Some("fabric")
    } else if inst.is_neoforge() {
        Some("neoforge")
    } else {
        None
    }
}

pub fn fetch_bytes(client: &reqwest::blocking::Client, url: &str) -> Result<Vec<u8>, String> {
    let resp = client
        .get(url)
        .send()
        .map_err(|e| format!("GET {url} failed: {e}"))?;
    if !resp.status().is_success() {
        return Err(format!("GET {url} failed: HTTP {}", resp.status()));
    }
    let bytes = resp.bytes().map_err(|e| format!("GET {url} failed: {e}"))?;
    Ok(bytes.to_vec())
}

pub fn url_encode(s: &str) -> String {
    let mut out = String::new();
    for b in s.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(b as char)
            }
            _ => out.push_str(&format!("%{b:02X}")),
        }
    }
    out
}

pub fn search(
    client: &reqwest::blocking::Client,
    query: &str,
    loader: &str,
    mc: &str,
    limit: u32,
) -> Result<SearchResponse, String> {
    let mut facets: Vec<Vec<String>> = vec![vec!["project_type:mod".to_string()]];
    facets.push(vec![format!("categories:{loader}")]);
    if !mc.is_empty() {
        facets.push(vec![format!("versions:{mc}")]);
    }
    let facets_text = serde_json::to_string(&facets).map_err(|e| e.to_string())?;
    let url = format!(
        "{API}/search?query={}&limit={limit}&facets={}",
        url_encode(query.trim()),
        url_encode(&facets_text)
    );
    let text = http::fetch_text(client, &url)?;
    serde_json::from_str(&text).map_err(|e| format!("Bad Modrinth search response: {e}"))
}

pub fn fetch_versions(
    client: &reqwest::blocking::Client,
    project_id: &str,
    loader: &str,
    mc: &str,
) -> Result<Vec<ModVersion>, String> {
    let mut url = format!(
        "{API}/project/{}/version?loaders={}",
        url_encode(project_id),
        url_encode(&format!("[\"{loader}\"]"))
    );
    if !mc.is_empty() {
        url.push_str(&format!(
            "&game_versions={}",
            url_encode(&format!("[\"{mc}\"]"))
        ));
    }
    let text = http::fetch_text(client, &url)?;
    serde_json::from_str(&text).map_err(|e| format!("Bad Modrinth version response: {e}"))
}

pub fn fetch_version(
    client: &reqwest::blocking::Client,
    version_id: &str,
) -> Result<ModVersion, String> {
    let url = format!("{API}/version/{}", url_encode(version_id));
    let text = http::fetch_text(client, &url)?;
    serde_json::from_str(&text).map_err(|e| format!("Bad Modrinth version response: {e}"))
}

fn primary_file(v: &ModVersion) -> Option<&ModFile> {
    v.files
        .iter()
        .find(|f| f.primary)
        .or_else(|| v.files.first())
        .filter(|f| !f.url.is_empty() && !f.filename.is_empty())
}

fn safe_filename(name: &str) -> String {
    name.chars()
        .map(|c| match c {
            '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|' => '_',
            _ => c,
        })
        .collect()
}

fn download_version(
    client: &reqwest::blocking::Client,
    v: &ModVersion,
    mods_dir: &Path,
    saved: &mut Vec<String>,
) -> Result<(), String> {
    let Some(file) = primary_file(v) else {
        return Ok(());
    };
    let dest = mods_dir.join(safe_filename(&file.filename));
    let sha1 = file.hashes.get("sha1").cloned();
    http::download_one(
        client,
        &Job {
            url: file.url.clone(),
            dest,
            sha1,
        },
    )?;
    if !saved.contains(&file.filename) {
        saved.push(file.filename.clone());
    }
    Ok(())
}

/// Download the primary file of the version and its required dependencies into `mods_dir`.
/// Returns the saved file names. Files that already exist with the same SHA-1 are kept.
pub fn install_version(
    client: &reqwest::blocking::Client,
    version: &ModVersion,
    mods_dir: &Path,
) -> Result<Vec<String>, String> {
    install_version_progress(client, version, mods_dir, None, &mut |_, _| {})
}

fn download_version_progress(
    client: &reqwest::blocking::Client,
    v: &ModVersion,
    mods_dir: &Path,
    file_choice: Option<(usize, String)>,
    saved: &mut Vec<String>,
    progress: &mut dyn FnMut(&str, f32),
    index: usize,
    total: usize,
) -> Result<(), String> {
    let chosen = match file_choice {
        Some((i, name)) => v
            .files
            .get(i)
            .map(|f| (f.clone(), safe_filename(&name)))
            .filter(|(_, n)| !n.is_empty()),
        None => primary_file(v).map(|f| (f.clone(), safe_filename(&f.filename))),
    };
    let Some((file, name)) = chosen else {
        return Ok(());
    };
    let dest = mods_dir.join(&name);
    let base = index as f32 / total.max(1) as f32;
    let span = 1.0 / total.max(1) as f32;
    let label = format!("Downloading {name}");
    let sha1 = file.hashes.get("sha1").cloned();
    http::download_one_progress(
        client,
        &Job {
            url: file.url.clone(),
            dest,
            sha1,
        },
        &mut |done, tot| {
            let f = match tot {
                Some(t) if t > 0 => done as f32 / t as f32,
                _ => 0.0,
            };
            progress(&label, base + span * f.clamp(0.0, 1.0));
        },
    )?;
    saved.push(name);
    Ok(())
}

/// Install a version with progress reports. `file_choice` is an optional
/// (file index, target file name) pair. Required dependencies are included.
pub fn install_version_progress(
    client: &reqwest::blocking::Client,
    version: &ModVersion,
    mods_dir: &Path,
    file_choice: Option<(usize, String)>,
    progress: &mut dyn FnMut(&str, f32),
) -> Result<Vec<String>, String> {
    fs::create_dir_all(mods_dir)
        .map_err(|e| format!("Cannot create mods folder ({}): {e}", mods_dir.display()))?;
    progress("Checking dependencies", 0.02);
    let mut deps = Vec::new();
    for dep in &version.dependencies {
        if dep.dependency_type != "required" {
            continue;
        }
        let Some(vid) = &dep.version_id else {
            continue;
        };
        if let Ok(dv) = fetch_version(client, vid) {
            deps.push(dv);
        }
    }
    let total = 1 + deps.len();
    let mut saved = Vec::new();
    download_version_progress(
        client,
        version,
        mods_dir,
        file_choice,
        &mut saved,
        progress,
        0,
        total,
    )?;
    for (i, dv) in deps.iter().enumerate() {
        download_version_progress(client, dv, mods_dir, None, &mut saved, progress, i + 1, total)?;
    }
    Ok(saved)
}

/// Find the newest matching version of a project and install it.
pub fn install_latest(
    client: &reqwest::blocking::Client,
    project_id: &str,
    loader: &str,
    mc: &str,
    mods_dir: &Path,
) -> Result<Vec<String>, String> {
    let versions = fetch_versions(client, project_id, loader, mc)?;
    let Some(latest) = versions.first() else {
        return Err("No version of this mod matches the instance version and loader.".to_string());
    };
    install_version(client, latest, mods_dir)
}

pub fn mods_dir(inst: &Instance) -> std::path::PathBuf {
    inst.minecraft_dir().join("mods")
}

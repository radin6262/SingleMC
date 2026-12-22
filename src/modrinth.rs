#![allow(dead_code)]

use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::http::{self, Job};
use crate::instances::Instance;

pub const API: &str = "https://api.modrinth.com/v2";
const META_FILE: &str = ".singlemc-mods.json";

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

/// One mod that is recorded as installed in an instance.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct InstalledMod {
    #[serde(default)]
    pub project_id: String,
    #[serde(default)]
    pub version_id: String,
    #[serde(default)]
    pub filename: String,
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub version_number: String,
}

/// One row in the instance Mods tab.
#[derive(Clone, Debug)]
pub struct ModListEntry {
    pub title: String,
    pub filename: String,
    pub version: String,
    pub project_id: String,
}

/// Modrinth search loader names for an instance.
/// Quilt lists only projects that support Quilt.
pub fn loaders_for(inst: &Instance) -> Vec<&'static str> {
    if inst.is_fabric() {
        vec!["fabric"]
    } else if inst.is_quilt() {
        vec!["quilt"]
    } else if inst.is_neoforge() {
        vec!["neoforge"]
    } else {
        Vec::new()
    }
}

/// Loader names for the versions endpoint. A Quilt instance asks for Fabric
/// files too, then `versions_for` removes the ones that do not support Quilt.
pub fn version_loaders(inst: &Instance) -> Vec<&'static str> {
    if inst.is_quilt() {
        vec!["quilt", "fabric"]
    } else {
        loaders_for(inst)
    }
}

/// Main Modrinth loader name for an instance. None for Vanilla instances.
pub fn loader_for(inst: &Instance) -> Option<&'static str> {
    loaders_for(inst).into_iter().next()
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
    kind: &str,
    loaders: &[&str],
    mc: &str,
    limit: u32,
) -> Result<SearchResponse, String> {
    let mut facets: Vec<Vec<String>> = vec![vec![format!("project_type:{kind}")]];
    if !loaders.is_empty() {
        facets.push(
            loaders
                .iter()
                .map(|l| format!("categories:{l}"))
                .collect(),
        );
    }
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
    loaders: &[&str],
    mc: &str,
) -> Result<Vec<ModVersion>, String> {
    let loader_json = serde_json::to_string(loaders).map_err(|e| e.to_string())?;
    let mut url = format!(
        "{API}/project/{}/version?loaders={}",
        url_encode(project_id),
        url_encode(&loader_json)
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

#[derive(Clone, Debug, Default, Deserialize)]
struct ProjectInfo {
    #[serde(default)]
    loaders: Vec<String>,
}

/// Loader names that the whole project supports on Modrinth.
pub fn project_loaders(client: &reqwest::blocking::Client, project_id: &str) -> Vec<String> {
    let url = format!("{API}/project/{}", url_encode(project_id));
    let mut out = Vec::new();
    if let Ok(text) = http::fetch_text(client, &url) {
        if let Ok(p) = serde_json::from_str::<ProjectInfo>(&text) {
            out = p.loaders;
        }
    }
    out
}

/// A version is used on Quilt only when it lists Quilt, or when the project
/// lists Quilt as a supported loader (known compatible).
fn filter_quilt_versions(
    client: &reqwest::blocking::Client,
    project_id: &str,
    versions: Vec<ModVersion>,
) -> Vec<ModVersion> {
    let project_quilt = project_loaders(client, project_id)
        .iter()
        .any(|l| l == "quilt");
    versions
        .into_iter()
        .filter(|v| project_quilt || v.loaders.iter().any(|l| l == "quilt"))
        .collect()
}

/// Versions for an instance. On Quilt, Fabric-only projects are removed.
pub fn versions_for(
    client: &reqwest::blocking::Client,
    project_id: &str,
    loaders: &[&str],
    mc: &str,
    quilt: bool,
) -> Result<Vec<ModVersion>, String> {
    let list = fetch_versions(client, project_id, loaders, mc)?;
    if quilt {
        Ok(filter_quilt_versions(client, project_id, list))
    } else {
        Ok(list)
    }
}

// ---------- installed mod records ----------

pub fn read_installed(mods_dir: &Path) -> Vec<InstalledMod> {
    fs::read_to_string(mods_dir.join(META_FILE))
        .ok()
        .and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or_default()
}

pub fn write_installed(mods_dir: &Path, list: &[InstalledMod]) {
    if let Ok(text) = serde_json::to_string_pretty(list) {
        let _ = fs::write(mods_dir.join(META_FILE), text);
    }
}

pub(crate) fn record_installed(mods_dir: &Path, v: &ModVersion, filename: &str) {
    let mut list = read_installed(mods_dir);
    list.retain(|m| m.project_id != v.project_id);
    list.push(InstalledMod {
        project_id: v.project_id.clone(),
        version_id: v.id.clone(),
        filename: filename.to_string(),
        title: if v.name.is_empty() {
            v.version_number.clone()
        } else {
            v.name.clone()
        },
        version_number: v.version_number.clone(),
    });
    write_installed(mods_dir, &list);
}

/// Remove the other jar files of the same project before a new version goes in.
pub(crate) fn remove_previous(mods_dir: &Path, project_id: &str, keep: &str) {
    let mut list = read_installed(mods_dir);
    let before = list.len();
    list.retain(|m| {
        if m.project_id == project_id && m.filename != keep {
            let _ = fs::remove_file(mods_dir.join(&m.filename));
            false
        } else {
            true
        }
    });
    if list.len() != before {
        write_installed(mods_dir, &list);
    }
}

/// List the installed mods for the instance Mods tab.
/// Jars without a record are shown by file name.
pub fn list_installed(mods_dir: &Path) -> Vec<ModListEntry> {
    let mut list = read_installed(mods_dir);
    list.retain(|m| mods_dir.join(&m.filename).is_file());
    let mut entries: Vec<ModListEntry> = list
        .iter()
        .map(|m| ModListEntry {
            title: if m.title.is_empty() {
                m.filename.clone()
            } else {
                m.title.clone()
            },
            filename: m.filename.clone(),
            version: m.version_number.clone(),
            project_id: m.project_id.clone(),
        })
        .collect();
    let known: HashSet<String> = list.iter().map(|m| m.filename.clone()).collect();
    if let Ok(rd) = fs::read_dir(mods_dir) {
        for e in rd.flatten() {
            let name = e.file_name().to_string_lossy().to_string();
            if !name.to_lowercase().ends_with(".jar") || known.contains(&name) {
                continue;
            }
            entries.push(ModListEntry {
                title: name.clone(),
                filename: name,
                version: String::new(),
                project_id: String::new(),
            });
        }
    }
    entries.sort_by(|a, b| a.title.to_lowercase().cmp(&b.title.to_lowercase()));
    entries
}

/// Read the installed mod records and find unknown jars with Modrinth file hashes.
pub fn identify_installed(
    client: &reqwest::blocking::Client,
    mods_dir: &Path,
) -> Vec<InstalledMod> {
    let mut list = read_installed(mods_dir);
    list.retain(|m| mods_dir.join(&m.filename).is_file());
    let known: HashSet<String> = list.iter().map(|m| m.filename.clone()).collect();
    let mut jars: Vec<(String, String)> = Vec::new();
    if let Ok(rd) = fs::read_dir(mods_dir) {
        for e in rd.flatten() {
            let name = e.file_name().to_string_lossy().to_string();
            if !name.to_lowercase().ends_with(".jar") || known.contains(&name) {
                continue;
            }
            if let Ok(hash) = http::file_sha1(&e.path()) {
                jars.push((name, hash));
            }
        }
    }
    if !jars.is_empty() {
        let hashes: Vec<&str> = jars.iter().map(|(_, h)| h.as_str()).collect();
        let body = serde_json::json!({ "hashes": hashes, "algorithm": "sha1" });
        if let Ok(resp) = client
            .post(format!("{API}/version_files"))
            .json(&body)
            .send()
        {
            if resp.status().is_success() {
                if let Ok(map) = resp.json::<HashMap<String, ModVersion>>() {
                    for (name, hash) in &jars {
                        if let Some(v) = map.get(hash) {
                            list.push(InstalledMod {
                                project_id: v.project_id.clone(),
                                version_id: v.id.clone(),
                                filename: name.clone(),
                                title: if v.name.is_empty() {
                                    v.version_number.clone()
                                } else {
                                    v.name.clone()
                                },
                                version_number: v.version_number.clone(),
                            });
                        }
                    }
                }
            }
        }
    }
    write_installed(mods_dir, &list);
    list
}

// ---------- dependencies ----------

/// Resolve required dependencies to the newest version for this instance.
/// A dependency that is already installed (any version) is skipped.
fn resolve_dependencies(
    client: &reqwest::blocking::Client,
    version: &ModVersion,
    loaders: &[&str],
    mc: &str,
    quilt: bool,
    installed_projects: &HashSet<String>,
    seen: &mut HashSet<String>,
    depth: usize,
    out: &mut Vec<ModVersion>,
) {
    if depth > 8 {
        return;
    }
    for dep in &version.dependencies {
        if dep.dependency_type != "required" {
            continue;
        }
        let mut project_id = dep.project_id.clone().unwrap_or_default();
        let mut fallback: Option<ModVersion> = None;
        if project_id.is_empty() {
            if let Some(vid) = &dep.version_id {
                if let Ok(v) = fetch_version(client, vid) {
                    project_id = v.project_id.clone();
                    fallback = Some(v);
                }
            }
        }
        if project_id.is_empty() || project_id == version.project_id {
            continue;
        }
        if installed_projects.contains(&project_id) || !seen.insert(project_id.clone()) {
            continue;
        }
        // Prefer the latest version for the instance, not the minimum version.
        let mut chosen: Option<ModVersion> = versions_for(client, &project_id, loaders, mc, quilt)
            .ok()
            .and_then(|mut list| {
                if list.is_empty() {
                    None
                } else {
                    Some(list.remove(0))
                }
            });
        if chosen.is_none() {
            if let Some(fb) = fallback {
                chosen = Some(fb);
            } else if let Some(vid) = &dep.version_id {
                if let Ok(v) = fetch_version(client, vid) {
                    chosen = Some(v);
                }
            }
        }
        if let Some(dv) = chosen {
            out.push(dv.clone());
            resolve_dependencies(
                client,
                &dv,
                loaders,
                mc,
                quilt,
                installed_projects,
                seen,
                depth + 1,
                out,
            );
        }
    }
}

// ---------- downloads ----------

fn primary_file(v: &ModVersion) -> Option<&ModFile> {
    v.files
        .iter()
        .find(|f| f.primary)
        .or_else(|| v.files.first())
        .filter(|f| !f.url.is_empty() && !f.filename.is_empty())
}

pub(crate) fn safe_filename(name: &str) -> String {
    name.chars()
        .map(|c| match c {
            '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|' => '_',
            _ => c,
        })
        .collect()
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
    remove_previous(mods_dir, &v.project_id, &name);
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
    record_installed(mods_dir, v, &name);
    saved.push(name);
    Ok(())
}

/// Install a version with progress reports. `file_choice` is an optional
/// (file index, target file name) pair. Missing required dependencies are
/// installed at their latest matching version.
pub fn install_version_progress(
    client: &reqwest::blocking::Client,
    version: &ModVersion,
    mods_dir: &Path,
    loaders: &[&str],
    mc: &str,
    quilt: bool,
    file_choice: Option<(usize, String)>,
    progress: &mut dyn FnMut(&str, f32),
) -> Result<Vec<String>, String> {
    fs::create_dir_all(mods_dir)
        .map_err(|e| format!("Cannot create mods folder ({}): {e}", mods_dir.display()))?;
    progress("Checking installed mods and dependencies", 0.02);
    let installed = identify_installed(client, mods_dir);
    let installed_projects: HashSet<String> =
        installed.iter().map(|m| m.project_id.clone()).collect();
    let mut seen: HashSet<String> = HashSet::new();
    seen.insert(version.project_id.clone());
    let mut deps: Vec<ModVersion> = Vec::new();
    resolve_dependencies(
        client,
        version,
        loaders,
        mc,
        quilt,
        &installed_projects,
        &mut seen,
        0,
        &mut deps,
    );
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
        download_version_progress(
            client,
            dv,
            mods_dir,
            None,
            &mut saved,
            progress,
            i + 1,
            total,
        )?;
    }
    Ok(saved)
}

/// Download one file of a version into a folder, with no mod records and
/// no dependency lookup. Used for resource packs and shader packs.
pub fn install_file_only_progress(
    client: &reqwest::blocking::Client,
    version: &ModVersion,
    dest_dir: &Path,
    file_choice: Option<(usize, String)>,
    progress: &mut dyn FnMut(&str, f32),
) -> Result<Vec<String>, String> {
    fs::create_dir_all(dest_dir)
        .map_err(|e| format!("Cannot create folder ({}): {e}", dest_dir.display()))?;
    let chosen = match file_choice {
        Some((i, name)) => version
            .files
            .get(i)
            .map(|f| (f.clone(), safe_filename(&name)))
            .filter(|(_, n)| !n.is_empty()),
        None => primary_file(version).map(|f| (f.clone(), safe_filename(&f.filename))),
    };
    let Some((file, name)) = chosen else {
        return Err("This version has no file.".to_string());
    };
    let label = format!("Downloading {name}");
    http::download_one_progress(
        client,
        &Job {
            url: file.url.clone(),
            dest: dest_dir.join(&name),
            sha1: file.hashes.get("sha1").cloned(),
        },
        &mut |done, tot| {
            let f = match tot {
                Some(t) if t > 0 => done as f32 / t as f32,
                _ => 0.0,
            };
            progress(&label, f.clamp(0.0, 1.0));
        },
    )?;
    Ok(vec![name])
}

/// Download the primary file of the version and its required dependencies.
pub fn install_version(
    client: &reqwest::blocking::Client,
    version: &ModVersion,
    mods_dir: &Path,
    loaders: &[&str],
    mc: &str,
    quilt: bool,
) -> Result<Vec<String>, String> {
    install_version_progress(client, version, mods_dir, loaders, mc, quilt, None, &mut |_, _| {})
}

/// Find the newest matching version of a project and install it.
pub fn install_latest(
    client: &reqwest::blocking::Client,
    project_id: &str,
    loaders: &[&str],
    mc: &str,
    mods_dir: &Path,
) -> Result<Vec<String>, String> {
    let versions = fetch_versions(client, project_id, loaders, mc)?;
    let Some(latest) = versions.first() else {
        return Err("No version of this mod matches the instance version and loader.".to_string());
    };
    install_version(client, latest, mods_dir, loaders, mc, false)
}

/// Remove one mod file and its record from the instance.
pub fn remove_mod(mods_dir: &Path, filename: &str) -> Result<(), String> {
    let path = mods_dir.join(safe_filename(filename));
    if path.is_file() {
        fs::remove_file(&path).map_err(|e| format!("Cannot delete {}: {e}", path.display()))?;
    }
    let mut list = read_installed(mods_dir);
    list.retain(|m| m.filename != filename);
    write_installed(mods_dir, &list);
    Ok(())
}

pub fn mods_dir(inst: &Instance) -> PathBuf {
    inst.minecraft_dir().join("mods")
}

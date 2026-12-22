#![allow(dead_code)]

use std::collections::{HashMap, HashSet};
use std::fs;
use std::io::Read;
use std::path::Path;

use serde::Deserialize;

use crate::http::{self, Job};
use crate::instances::{Instance, LoaderKind};
use crate::modpack;
use crate::modrinth::{self, ModDependency, ModFile, ModVersion, SearchHit, SearchResponse};

const API: &str = "https://api.curseforge.com/v1";
/// CurseForge API key published at https://cf.polymc.org/api.
const API_KEY: &str = "$2a$10$bL4bIL5pUWqfcO7KQtnMReakwtfHbNKh6v1uTpKlzhwoueEJQnPnm";

pub const CLASS_MOD: i32 = 6;
pub const CLASS_MODPACK: i32 = 4471;
pub const CLASS_RESOURCEPACK: i32 = 12;
pub const CLASS_SHADER: i32 = 6552;

const RELATION_REQUIRED: i32 = 3;

#[derive(Deserialize, Default)]
struct CfPage<T> {
    #[serde(default)]
    data: Vec<T>,
    #[serde(default)]
    pagination: CfPagination,
}

#[derive(Deserialize, Default)]
struct CfPagination {
    #[serde(default, rename = "totalCount")]
    total_count: u64,
}

#[derive(Deserialize, Default)]
struct CfData<T> {
    data: T,
}

#[derive(Deserialize, Default)]
struct CfMod {
    #[serde(default)]
    id: i64,
    #[serde(default)]
    name: String,
    #[serde(default)]
    slug: String,
    #[serde(default)]
    summary: String,
    #[serde(default, rename = "downloadCount")]
    download_count: u64,
    #[serde(default)]
    authors: Vec<CfAuthor>,
    #[serde(default)]
    categories: Vec<CfCategory>,
    #[serde(default)]
    logo: Option<CfLogo>,
}

#[derive(Deserialize, Default)]
struct CfAuthor {
    #[serde(default)]
    name: String,
}

#[derive(Deserialize, Default)]
struct CfCategory {
    #[serde(default)]
    name: String,
}

#[derive(Deserialize, Default)]
struct CfLogo {
    #[serde(default, rename = "thumbnailUrl")]
    thumbnail_url: String,
    #[serde(default)]
    url: String,
}

#[derive(Deserialize, Default)]
struct CfFile {
    #[serde(default)]
    id: i64,
    #[serde(default, rename = "displayName")]
    display_name: String,
    #[serde(default, rename = "fileName")]
    file_name: String,
    #[serde(default, rename = "releaseType")]
    release_type: i32,
    #[serde(default, rename = "fileDate")]
    file_date: String,
    #[serde(default, rename = "downloadUrl")]
    download_url: Option<String>,
    #[serde(default, rename = "gameVersions")]
    game_versions: Vec<String>,
    #[serde(default)]
    dependencies: Vec<CfDependency>,
    #[serde(default)]
    hashes: Vec<CfHash>,
    #[serde(default, rename = "downloadCount")]
    download_count: u64,
}

#[derive(Deserialize, Default, Clone)]
struct CfDependency {
    #[serde(default, rename = "modId")]
    mod_id: i64,
    #[serde(default, rename = "relationType")]
    relation_type: i32,
}

#[derive(Deserialize, Default, Clone)]
struct CfHash {
    #[serde(default)]
    algo: i32,
    #[serde(default)]
    value: String,
}

fn get_json<T: for<'de> Deserialize<'de>>(
    client: &reqwest::blocking::Client,
    url: &str,
) -> Result<T, String> {
    let resp = client
        .get(url)
        .header("x-api-key", API_KEY)
        .header("Accept", "application/json")
        .send()
        .map_err(|e| format!("GET {url} failed: {e}"))?;
    if !resp.status().is_success() {
        return Err(format!("GET {url} failed: HTTP {}", resp.status()));
    }
    let text = resp.text().map_err(|e| format!("GET {url} failed: {e}"))?;
    serde_json::from_str(&text).map_err(|e| format!("Bad CurseForge response: {e}"))
}

/// CurseForge mod loader type for an instance.
pub fn loader_type(inst: &Instance) -> Option<u32> {
    if inst.is_fabric() {
        Some(4)
    } else if inst.is_quilt() {
        Some(5)
    } else if inst.is_neoforge() {
        Some(6)
    } else {
        None
    }
}

/// Loader name as it appears in CurseForge `gameVersions`.
pub fn loader_label(inst: &Instance) -> Option<&'static str> {
    if inst.is_fabric() {
        Some("Fabric")
    } else if inst.is_quilt() {
        Some("Quilt")
    } else if inst.is_neoforge() {
        Some("NeoForge")
    } else {
        None
    }
}

fn map_hit(m: &CfMod) -> SearchHit {
    let author = m
        .authors
        .iter()
        .map(|a| a.name.trim())
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join(", ");
    let categories = m
        .categories
        .iter()
        .map(|c| c.name.clone())
        .filter(|s| !s.is_empty())
        .collect();
    let icon_url = m
        .logo
        .as_ref()
        .map(|l| {
            if !l.thumbnail_url.is_empty() {
                l.thumbnail_url.clone()
            } else {
                l.url.clone()
            }
        })
        .unwrap_or_default();
    SearchHit {
        project_id: m.id.to_string(),
        slug: m.slug.clone(),
        title: m.name.clone(),
        description: m.summary.clone(),
        author,
        categories,
        downloads: m.download_count,
        follows: 0,
        versions: Vec::new(),
        icon_url,
    }
}

/// Search CurseForge Minecraft projects of one class.
pub fn search(
    client: &reqwest::blocking::Client,
    query: &str,
    class_id: i32,
    mc: &str,
    loader: Option<u32>,
    limit: u32,
) -> Result<SearchResponse, String> {
    let mut url = format!(
        "{API}/mods/search?gameId=432&classId={class_id}&index=0&pageSize={}&sortField=2&sortOrder=desc",
        limit.clamp(1, 50)
    );
    let q = query.trim();
    if !q.is_empty() {
        url.push_str(&format!("&searchFilter={}", modrinth::url_encode(q)));
    }
    if !mc.is_empty() {
        url.push_str(&format!("&gameVersion={}", modrinth::url_encode(mc)));
    }
    if let Some(l) = loader {
        url.push_str(&format!("&modLoaderType={l}"));
    }
    let page: CfPage<CfMod> = get_json(client, &url)?;
    Ok(SearchResponse {
        total_hits: page.pagination.total_count.max(page.data.len() as u64),
        hits: page.data.iter().map(map_hit).collect(),
    })
}

fn sha1_of(file: &CfFile) -> Option<String> {
    file.hashes
        .iter()
        .find(|h| h.algo == 1)
        .map(|h| h.value.clone())
}

fn mc_versions_only(list: &[String]) -> Vec<String> {
    list.iter()
        .filter(|g| g.chars().next().map(|c| c.is_ascii_digit()).unwrap_or(false))
        .cloned()
        .collect()
}

fn file_to_version(mod_id: &str, f: &CfFile) -> ModVersion {
    let loaders: Vec<String> = f
        .game_versions
        .iter()
        .filter(|g| {
            matches!(
                g.to_ascii_lowercase().as_str(),
                "fabric" | "quilt" | "neoforge" | "forge"
            )
        })
        .map(|g| g.to_ascii_lowercase())
        .collect();
    let dependencies = f
        .dependencies
        .iter()
        .filter(|d| d.relation_type == RELATION_REQUIRED && d.mod_id > 0)
        .map(|d| ModDependency {
            version_id: None,
            project_id: Some(d.mod_id.to_string()),
            dependency_type: "required".to_string(),
        })
        .collect();
    let mut hashes = HashMap::new();
    if let Some(h) = sha1_of(f) {
        hashes.insert("sha1".to_string(), h);
    }
    let label = if f.display_name.trim().is_empty() {
        f.file_name.clone()
    } else {
        f.display_name.clone()
    };
    ModVersion {
        id: f.id.to_string(),
        project_id: mod_id.to_string(),
        name: label.clone(),
        version_number: label,
        version_type: match f.release_type {
            1 => "release",
            2 => "beta",
            _ => "alpha",
        }
        .to_string(),
        game_versions: mc_versions_only(&f.game_versions),
        loaders,
        date_published: f.file_date.clone(),
        downloads: f.download_count,
        files: vec![ModFile {
            url: f.download_url.clone().unwrap_or_default(),
            filename: f.file_name.clone(),
            primary: true,
            hashes,
        }],
        dependencies,
    }
}

fn fetch_files(
    client: &reqwest::blocking::Client,
    mod_id: &str,
    mc: &str,
    loader: Option<&str>,
) -> Result<Vec<CfFile>, String> {
    let url = format!(
        "{API}/mods/{}/files?pageSize=50&index=0",
        modrinth::url_encode(mod_id)
    );
    let page: CfPage<CfFile> = get_json(client, &url)?;
    Ok(page
        .data
        .into_iter()
        .filter(|f| {
            let mc_ok = mc.is_empty() || f.game_versions.iter().any(|g| g == mc);
            let loader_ok = match loader {
                Some(l) => f.game_versions.iter().any(|g| g.eq_ignore_ascii_case(l)),
                None => true,
            };
            mc_ok && loader_ok
        })
        .collect())
}

/// Files of a project as versions, newest first.
pub fn fetch_versions(
    client: &reqwest::blocking::Client,
    mod_id: &str,
    mc: &str,
    loader: Option<&str>,
) -> Result<Vec<ModVersion>, String> {
    let files = fetch_files(client, mod_id, mc, loader)?;
    Ok(files.iter().map(|f| file_to_version(mod_id, f)).collect())
}

/// Ask CurseForge for a download link when a file has no direct URL.
pub fn resolve_download_url(
    client: &reqwest::blocking::Client,
    mod_id: &str,
    file_id: &str,
) -> Result<String, String> {
    let url = format!(
        "{API}/mods/{}/files/{}/download-url",
        modrinth::url_encode(mod_id),
        modrinth::url_encode(file_id)
    );
    let d: CfData<String> = get_json(client, &url)?;
    let u = d.data.trim().to_string();
    if u.is_empty() {
        Err("CurseForge did not return a download link.".to_string())
    } else {
        Ok(u)
    }
}

fn download_file_progress(
    client: &reqwest::blocking::Client,
    version: &ModVersion,
    url: &str,
    filename: &str,
    dest_dir: &Path,
    progress: &mut dyn FnMut(&str, f32),
    base: f32,
    span: f32,
) -> Result<String, String> {
    let url = if url.is_empty() {
        resolve_download_url(client, &version.project_id, &version.id)?
    } else {
        url.to_string()
    };
    let name = modrinth::safe_filename(filename);
    let dest = dest_dir.join(&name);
    let sha1 = version.files.iter().find_map(|f| f.hashes.get("sha1").cloned());
    let label = format!("Downloading {name}");
    progress(&label, base);
    http::download_one_progress(
        client,
        &Job {
            url,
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
    Ok(name)
}

fn chosen_file(
    version: &ModVersion,
    file_choice: Option<(usize, String)>,
) -> Option<(ModFile, String)> {
    match file_choice {
        Some((i, name)) => version
            .files
            .get(i)
            .map(|f| (f.clone(), modrinth::safe_filename(&name)))
            .filter(|(_, n)| !n.is_empty()),
        None => version
            .files
            .first()
            .map(|f| (f.clone(), modrinth::safe_filename(&f.filename)))
            .filter(|(_, n)| !n.is_empty()),
    }
}

#[allow(clippy::too_many_arguments)]
fn resolve_dependencies(
    client: &reqwest::blocking::Client,
    version: &ModVersion,
    mc: &str,
    loader: Option<&str>,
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
        let Some(project_id) = dep.project_id.clone() else {
            continue;
        };
        if project_id.is_empty() || project_id == version.project_id {
            continue;
        }
        if installed_projects.contains(&project_id) || !seen.insert(project_id.clone()) {
            continue;
        }
        let chosen = fetch_versions(client, &project_id, mc, loader)
            .ok()
            .and_then(|mut list| if list.is_empty() { None } else { Some(list.remove(0)) });
        if let Some(dv) = chosen {
            out.push(dv.clone());
            resolve_dependencies(
                client,
                &dv,
                mc,
                loader,
                installed_projects,
                seen,
                depth + 1,
                out,
            );
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn install_one(
    client: &reqwest::blocking::Client,
    version: &ModVersion,
    file_choice: Option<(usize, String)>,
    mods_dir: &Path,
    progress: &mut dyn FnMut(&str, f32),
    index: usize,
    total: usize,
    saved: &mut Vec<String>,
) -> Result<(), String> {
    let Some((file, name)) = chosen_file(version, file_choice) else {
        return Ok(());
    };
    modrinth::remove_previous(mods_dir, &version.project_id, &name);
    let base = index as f32 / total.max(1) as f32;
    let span = 1.0 / total.max(1) as f32;
    download_file_progress(
        client,
        version,
        &file.url,
        &name,
        mods_dir,
        progress,
        base,
        span,
    )?;
    modrinth::record_installed(mods_dir, version, &name);
    saved.push(name);
    Ok(())
}

/// Install a CurseForge mod and its missing required dependencies.
pub fn install_mod_progress(
    client: &reqwest::blocking::Client,
    version: &ModVersion,
    file_choice: Option<(usize, String)>,
    mods_dir: &Path,
    mc: &str,
    loader: Option<&str>,
    progress: &mut dyn FnMut(&str, f32),
) -> Result<Vec<String>, String> {
    fs::create_dir_all(mods_dir)
        .map_err(|e| format!("Cannot create mods folder ({}): {e}", mods_dir.display()))?;
    progress("Checking installed mods and dependencies", 0.02);
    let installed = modrinth::identify_installed(client, mods_dir);
    let installed_projects: HashSet<String> =
        installed.iter().map(|m| m.project_id.clone()).collect();
    let mut seen: HashSet<String> = HashSet::new();
    seen.insert(version.project_id.clone());
    let mut deps: Vec<ModVersion> = Vec::new();
    resolve_dependencies(
        client,
        version,
        mc,
        loader,
        &installed_projects,
        &mut seen,
        0,
        &mut deps,
    );
    let total = 1 + deps.len();
    let mut saved = Vec::new();
    install_one(
        client,
        version,
        file_choice,
        mods_dir,
        progress,
        0,
        total,
        &mut saved,
    )?;
    for (i, dv) in deps.iter().enumerate() {
        install_one(
            client,
            dv,
            None,
            mods_dir,
            progress,
            i + 1,
            total,
            &mut saved,
        )?;
    }
    Ok(saved)
}

/// Download one CurseForge file (resource pack, shader pack, or a single mod file).
pub fn download_version_file_progress(
    client: &reqwest::blocking::Client,
    version: &ModVersion,
    file_choice: Option<(usize, String)>,
    dest_dir: &Path,
    progress: &mut dyn FnMut(&str, f32),
) -> Result<Vec<String>, String> {
    fs::create_dir_all(dest_dir)
        .map_err(|e| format!("Cannot create folder ({}): {e}", dest_dir.display()))?;
    let Some((file, name)) = chosen_file(version, file_choice) else {
        return Err("This version has no file.".to_string());
    };
    download_file_progress(
        client,
        version,
        &file.url,
        &name,
        dest_dir,
        progress,
        0.0,
        1.0,
    )?;
    Ok(vec![name])
}

// ---------- CurseForge modpacks (zip with manifest.json) ----------

#[derive(Deserialize, Default)]
struct ManifestRoot {
    #[serde(default)]
    minecraft: ManifestMc,
    #[serde(default)]
    name: String,
    #[serde(default)]
    version: String,
    #[serde(default)]
    files: Vec<ManifestItem>,
    #[serde(default)]
    overrides: String,
}

#[derive(Deserialize, Default)]
struct ManifestMc {
    #[serde(default)]
    version: String,
    #[serde(default, rename = "modLoaders")]
    mod_loaders: Vec<ManifestLoader>,
}

#[derive(Deserialize, Default)]
struct ManifestLoader {
    #[serde(default)]
    id: String,
    #[serde(default)]
    primary: bool,
}

fn default_true() -> bool {
    true
}

#[derive(Deserialize, Default)]
struct ManifestItem {
    #[serde(default, rename = "projectID")]
    project_id: i64,
    #[serde(default, rename = "fileID")]
    file_id: i64,
    #[serde(default = "default_true")]
    required: bool,
}

fn read_manifest(path: &Path) -> Result<ManifestRoot, String> {
    let file = fs::File::open(path).map_err(|e| format!("Cannot open modpack: {e}"))?;
    let mut zip = zip::ZipArchive::new(file)
        .map_err(|e| format!("This file is not a valid modpack: {e}"))?;
    let mut entry = zip
        .by_name("manifest.json")
        .map_err(|_| "This zip file has no CurseForge manifest.json.".to_string())?;
    let mut text = String::new();
    entry
        .read_to_string(&mut text)
        .map_err(|e| format!("Cannot read modpack manifest: {e}"))?;
    serde_json::from_str(&text).map_err(|e| format!("Bad modpack manifest: {e}"))
}

/// Summary of a CurseForge modpack zip.
pub struct CfPackInfo {
    pub name: String,
    pub version: String,
    pub mc_version: String,
    pub loader: LoaderKind,
    pub loader_version: String,
    pub files: usize,
    pub overrides: String,
}

pub fn read_pack_manifest(path: &Path) -> Result<CfPackInfo, String> {
    let root = read_manifest(path)?;
    let primary = root
        .minecraft
        .mod_loaders
        .iter()
        .find(|l| l.primary)
        .or_else(|| root.minecraft.mod_loaders.first());
    let (loader, loader_version) = match primary.map(|l| l.id.trim()).filter(|s| !s.is_empty()) {
        None => (LoaderKind::Vanilla, String::new()),
        Some(id) => {
            let (kind, ver) = id.split_once('-').unwrap_or((id, ""));
            let ver = ver.to_string();
            match kind.to_ascii_lowercase().as_str() {
                "fabric" => (LoaderKind::Fabric, ver),
                "quilt" => (LoaderKind::Quilt, ver),
                "neoforge" => (LoaderKind::NeoForge, ver),
                "forge" => {
                    return Err(
                        "Forge modpacks are not supported yet. Use Fabric, Quilt or NeoForge packs."
                            .to_string(),
                    )
                }
                other => return Err(format!("Unknown mod loader: {other}")),
            }
        }
    };
    let name = if root.name.trim().is_empty() {
        path.file_stem()
            .map(|s| s.to_string_lossy().to_string())
            .unwrap_or_else(|| "Modpack".to_string())
    } else {
        root.name.trim().to_string()
    };
    let overrides = if root.overrides.trim().is_empty() {
        "overrides".to_string()
    } else {
        root.overrides.trim().to_string()
    };
    Ok(CfPackInfo {
        name,
        version: root.version,
        mc_version: root.minecraft.version,
        loader,
        loader_version,
        files: root.files.iter().filter(|f| f.required).count(),
        overrides,
    })
}

/// Build a file list for a CurseForge modpack from its manifest.
pub fn pack_index(
    client: &reqwest::blocking::Client,
    archive: &Path,
) -> Result<modpack::PackIndex, String> {
    let root = read_manifest(archive)?;
    let mut files = Vec::new();
    for item in root.files.iter().filter(|f| f.required) {
        let url = format!(
            "{API}/mods/{}/files/{}",
            item.project_id, item.file_id
        );
        let d: CfData<CfFile> = get_json(client, &url)?;
        let f = d.data;
        let dl = match f.download_url.clone().filter(|u| !u.trim().is_empty()) {
            Some(u) => u,
            None => resolve_download_url(
                client,
                &item.project_id.to_string(),
                &item.file_id.to_string(),
            )?,
        };
        let mut hashes = HashMap::new();
        if let Some(h) = sha1_of(&f) {
            hashes.insert("sha1".to_string(), h);
        }
        files.push(modpack::PackFile {
            path: format!("mods/{}", modrinth::safe_filename(&f.file_name)),
            hashes,
            downloads: vec![dl],
            env: None,
        });
    }
    Ok(modpack::PackIndex {
        name: root.name,
        version_id: root.version,
        files,
        dependencies: HashMap::new(),
    })
}

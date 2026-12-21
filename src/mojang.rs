use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::mpsc::Sender;

use crate::app::Event;
use crate::http::{self, Job};
use crate::paths::Dirs;

pub const MANIFEST_URL: &str = "https://piston-meta.mojang.com/mc/game/version_manifest_v2.json";
pub const RESOURCES_URL: &str = "https://resources.download.minecraft.net";
pub const LIBRARIES_URL: &str = "https://libraries.minecraft.net/";

const NATIVE_KEYS: &[&str] = &[
    "natives-windows",
    "natives-windows-arm64",
    "natives-macos",
    "natives-macos-arm64",
    "natives-linux",
    "natives-linux-arm64",
];

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct VersionEntry {
    pub id: String,
    #[serde(rename = "type")]
    pub kind: String,
    pub url: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Latest {
    pub release: String,
    pub snapshot: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct VersionManifest {
    pub latest: Latest,
    pub versions: Vec<VersionEntry>,
}

pub fn parse_manifest(text: &str) -> Result<VersionManifest, String> {
    serde_json::from_str(text).map_err(|e| format!("Bad version manifest: {e}"))
}

pub fn load_cached_manifest(dirs: &Dirs) -> Option<VersionManifest> {
    let t = fs::read_to_string(dirs.manifest_cache()).ok()?;
    parse_manifest(&t).ok()
}

pub fn fetch_manifest(client: &reqwest::blocking::Client) -> Result<(VersionManifest, String), String> {
    let text = http::fetch_text(client, MANIFEST_URL)?;
    let m = parse_manifest(&text)?;
    Ok((m, text))
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct VersionJson {
    pub id: String,
    #[serde(rename = "type")]
    pub kind: Option<String>,
    pub main_class: Option<String>,
    pub inherits_from: Option<String>,
    pub minecraft_arguments: Option<String>,
    pub arguments: Option<Arguments>,
    pub libraries: Option<Vec<Library>>,
    pub asset_index: Option<AssetIndexRef>,
    pub assets: Option<String>,
    pub downloads: Option<Downloads>,
    pub java_version: Option<JavaVersion>,
    pub logging: Option<Logging>,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct Arguments {
    pub game: Vec<Value>,
    pub jvm: Vec<Value>,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct Library {
    pub name: String,
    pub downloads: Option<LibDownloads>,
    pub natives: Option<HashMap<String, String>>,
    pub rules: Option<Vec<Rule>>,
    pub extract: Option<Extract>,
    pub url: Option<String>,
    pub sha1: Option<String>,
    pub size: Option<u64>,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct LibDownloads {
    pub artifact: Option<Artifact>,
    pub classifiers: Option<HashMap<String, Artifact>>,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct Artifact {
    pub path: Option<String>,
    pub sha1: Option<String>,
    pub size: Option<u64>,
    pub url: String,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct Extract {
    pub exclude: Vec<String>,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct Rule {
    pub action: String,
    pub os: Option<OsRule>,
    pub features: Option<HashMap<String, bool>>,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct OsRule {
    pub name: Option<String>,
    pub version: Option<String>,
    pub arch: Option<String>,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct AssetIndexRef {
    pub id: String,
    pub sha1: Option<String>,
    pub size: Option<u64>,
    pub total_size: Option<u64>,
    pub url: String,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct Downloads {
    pub client: Option<Artifact>,
    pub server: Option<Artifact>,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct JavaVersion {
    pub component: Option<String>,
    pub major_version: Option<u32>,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct Logging {
    pub client: Option<LoggingClient>,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct LoggingClient {
    pub argument: Option<String>,
    pub file: Option<LogFile>,
    #[serde(rename = "type")]
    pub kind: Option<String>,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct LogFile {
    pub id: String,
    pub sha1: Option<String>,
    pub size: Option<u64>,
    pub url: String,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct AssetIndexFile {
    pub objects: HashMap<String, AssetObj>,
    #[serde(rename = "virtual")]
    pub virtual_: Option<bool>,
    pub map_to_resources: Option<bool>,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct AssetObj {
    pub hash: String,
    pub size: u64,
}

pub fn os_name() -> &'static str {
    if cfg!(target_os = "windows") {
        "windows"
    } else if cfg!(target_os = "macos") {
        "osx"
    } else {
        "linux"
    }
}

pub fn os_arch() -> &'static str {
    if cfg!(target_arch = "x86") {
        "x86"
    } else if cfg!(target_arch = "aarch64") {
        "arm64"
    } else {
        "x64"
    }
}

pub fn rules_allow(rules: &Option<Vec<Rule>>) -> bool {
    let Some(rules) = rules else { return true };
    if rules.is_empty() {
        return true;
    }
    let mut allowed = false;
    for r in rules {
        if !rule_matches(r) {
            continue;
        }
        allowed = r.action == "allow";
    }
    allowed
}

fn rule_matches(r: &Rule) -> bool {
    if let Some(os) = &r.os {
        if let Some(n) = &os.name {
            if n != os_name() {
                return false;
            }
        }
        if let Some(a) = &os.arch {
            if a != os_arch() {
                return false;
            }
        }
    }
    if let Some(features) = &r.features {
        for (k, v) in features {
            // SingleMC does not enable demo mode or custom resolution features here.
            let actual = false;
            let _ = k;
            if actual != *v {
                return false;
            }
        }
    }
    true
}

pub fn maven_to_path(name: &str) -> String {
    let (coord, ext) = match name.split_once('@') {
        Some((a, b)) => (a, b),
        None => (name, "jar"),
    };
    let parts: Vec<&str> = coord.split(':').collect();
    if parts.len() < 3 {
        return format!("{name}.jar");
    }
    let (group, artifact, version) = (parts[0], parts[1], parts[2]);
    let mut fname = format!("{artifact}-{version}");
    if let Some(c) = parts.get(3) {
        fname.push('-');
        fname.push_str(c);
    }
    fname.push('.');
    fname.push_str(ext);
    format!("{}/{artifact}/{version}/{fname}", group.replace('.', "/"))
}

pub fn library_rel_path(lib: &Library) -> Option<String> {
    if let Some(a) = lib.downloads.as_ref().and_then(|d| d.artifact.as_ref()) {
        if let Some(p) = &a.path {
            if !p.is_empty() {
                return Some(p.clone());
            }
        }
    }
    if !lib.name.is_empty() {
        return Some(maven_to_path(&lib.name));
    }
    None
}

pub fn is_native_jar(lib: &Library) -> bool {
    if lib.natives.is_some() {
        return true;
    }
    if let Some(a) = lib.downloads.as_ref().and_then(|d| d.artifact.as_ref()) {
        if let Some(p) = &a.path {
            if p.contains("natives-") {
                return true;
            }
        }
    }
    NATIVE_KEYS.iter().any(|k| lib.name.contains(k))
}

fn artifact_url(lib: &Library, art: Option<&Artifact>, rel: &str) -> String {
    if let Some(a) = art {
        if !a.url.is_empty() {
            return a.url.clone();
        }
    }
    let base = lib
        .url
        .clone()
        .filter(|u| !u.is_empty())
        .unwrap_or_else(|| LIBRARIES_URL.to_string());
    if base.ends_with('/') {
        format!("{base}{rel}")
    } else {
        format!("{base}/{rel}")
    }
}

fn push_job(
    dirs: &Dirs,
    jobs: &mut Vec<Job>,
    seen: &mut HashSet<PathBuf>,
    rel: String,
    url: String,
    sha1: Option<String>,
) {
    let dest = dirs.libraries.join(rel);
    if seen.insert(dest.clone()) && !url.is_empty() {
        jobs.push(Job { url, dest, sha1 });
    }
}

pub fn library_jobs(dirs: &Dirs, libs: &[Library], jobs: &mut Vec<Job>, seen: &mut HashSet<PathBuf>) {
    for lib in libs {
        if !rules_allow(&lib.rules) {
            continue;
        }
        let art = lib.downloads.as_ref().and_then(|d| d.artifact.as_ref());
        if let Some(rel) = library_rel_path(lib) {
            let url = artifact_url(lib, art, &rel);
            let sha = art
                .and_then(|a| a.sha1.clone())
                .or_else(|| lib.sha1.clone());
            push_job(dirs, jobs, seen, rel, url, sha);
        }
        if let Some(natives) = &lib.natives {
            if let Some(tpl) = natives.get(os_name()) {
                let bits = if cfg!(target_pointer_width = "32") { "32" } else { "64" };
                let classifier = tpl.replace("${arch}", bits);
                let cart = lib
                    .downloads
                    .as_ref()
                    .and_then(|d| d.classifiers.as_ref())
                    .and_then(|c| c.get(&classifier));
                let rel = cart
                    .and_then(|a| a.path.clone())
                    .filter(|p| !p.is_empty())
                    .unwrap_or_else(|| maven_to_path(&format!("{}:{}", lib.name, classifier)));
                let url = match cart {
                    Some(a) if !a.url.is_empty() => a.url.clone(),
                    _ => artifact_url(lib, None, &rel),
                };
                let sha = cart.and_then(|a| a.sha1.clone());
                push_job(dirs, jobs, seen, rel, url, sha);
            }
        }
    }
}

pub fn progress(tx: &Sender<Event>, key: &str, status: &str, frac: f32) {
    let _ = tx.send(Event::InstallProgress {
        key: key.to_string(),
        status: status.to_string(),
        frac,
    });
}

/// Download and unpack one Minecraft version into the shared folders.
/// `base` and `scale` let callers map the progress into a part of a larger task.
pub fn install_vanilla(
    dirs: &Dirs,
    client: &reqwest::blocking::Client,
    version_id: &str,
    game_dir: &Path,
    tx: &Sender<Event>,
    key: &str,
    base: f32,
    scale: f32,
) -> Result<(), String> {
    let p = |status: &str, f: f32| progress(tx, key, status, base + scale * f.clamp(0.0, 1.0));

    p(&format!("Fetching version list"), 0.0);
    let (manifest, text) = fetch_manifest(client)?;
    let _ = fs::write(dirs.manifest_cache(), &text);
    let entry = manifest
        .versions
        .iter()
        .find(|v| v.id == version_id)
        .ok_or_else(|| format!("Version {version_id} is not in the Mojang list"))?;

    p(&format!("Downloading version file ({version_id})"), 0.03);
    let vtext = http::fetch_text(client, &entry.url)?;
    let vj: VersionJson =
        serde_json::from_str(&vtext).map_err(|e| format!("Bad version json: {e}"))?;
    let json_path = dirs.version_json(version_id);
    if let Some(parent) = json_path.parent() {
        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    fs::write(&json_path, &vtext).map_err(|e| e.to_string())?;

    let libs = vj.libraries.clone().unwrap_or_default();
    let mut jobs: Vec<Job> = Vec::new();
    let mut seen: HashSet<PathBuf> = HashSet::new();
    library_jobs(dirs, &libs, &mut jobs, &mut seen);

    if let Some(client_dl) = vj.downloads.as_ref().and_then(|d| d.client.as_ref()) {
        if !client_dl.url.is_empty() {
            jobs.push(Job {
                url: client_dl.url.clone(),
                dest: dirs.version_jar(version_id),
                sha1: client_dl.sha1.clone(),
            });
        }
    }
    if let Some(lc) = vj.logging.as_ref().and_then(|l| l.client.as_ref()) {
        if let Some(f) = &lc.file {
            if !f.url.is_empty() && !f.id.is_empty() {
                jobs.push(Job {
                    url: f.url.clone(),
                    dest: dirs.log_configs().join(&f.id),
                    sha1: f.sha1.clone(),
                });
            }
        }
    }

    p("Downloading libraries and client", 0.05);
    http::download_all(client, &jobs, 6, &|done, total| {
        p(
            &format!("Downloading libraries and client ({done}/{total})"),
            0.05 + 0.22 * (done as f32 / total.max(1) as f32),
        );
    })?;

    if let Some(ai) = &vj.asset_index {
        if !ai.url.is_empty() && !ai.id.is_empty() {
            p("Downloading asset index", 0.28);
            let idx_path = dirs.asset_index_file(&ai.id);
            http::download_one(
                client,
                &Job {
                    url: ai.url.clone(),
                    dest: idx_path.clone(),
                    sha1: ai.sha1.clone(),
                },
            )?;
            let idx_text = fs::read_to_string(&idx_path).map_err(|e| e.to_string())?;
            let index: AssetIndexFile =
                serde_json::from_str(&idx_text).map_err(|e| format!("Bad asset index: {e}"))?;
            let objects_dir = dirs.assets_objects();
            let mut ajobs: Vec<Job> = Vec::new();
            let mut hashes: HashSet<String> = HashSet::new();
            for obj in index.objects.values() {
                if obj.hash.len() < 2 || !hashes.insert(obj.hash.clone()) {
                    continue;
                }
                let rel = format!("{}/{}", &obj.hash[..2], obj.hash);
                ajobs.push(Job {
                    url: format!("{RESOURCES_URL}/{rel}"),
                    dest: objects_dir.join(&rel),
                    sha1: Some(obj.hash.clone()),
                });
            }
            p("Downloading assets", 0.30);
            http::download_all(client, &ajobs, 8, &|done, total| {
                p(
                    &format!("Downloading assets ({done}/{total})"),
                    0.30 + 0.68 * (done as f32 / total.max(1) as f32),
                );
            })?;

            let want_virtual = index.virtual_.unwrap_or(false);
            let want_resources = index.map_to_resources.unwrap_or(false);
            if want_virtual || want_resources {
                p("Copying legacy assets", 0.985);
                for (name, obj) in &index.objects {
                    if name.contains("..") || name.starts_with('/') {
                        continue;
                    }
                    let src = objects_dir.join(&obj.hash[..2.min(obj.hash.len())]).join(&obj.hash);
                    if !src.is_file() {
                        continue;
                    }
                    if want_virtual {
                        let dest = dirs.assets.join("virtual").join(&ai.id).join(name);
                        if !dest.exists() {
                            if let Some(par) = dest.parent() {
                                let _ = fs::create_dir_all(par);
                            }
                            let _ = fs::copy(&src, &dest);
                        }
                    }
                    if want_resources {
                        let dest = game_dir.join("resources").join(name);
                        if !dest.exists() {
                            if let Some(par) = dest.parent() {
                                let _ = fs::create_dir_all(par);
                            }
                            let _ = fs::copy(&src, &dest);
                        }
                    }
                }
            }
        }
    }

    p("Download complete", 1.0);
    Ok(())
}

/// Everything needed to start a profile after inheritance is resolved.
pub struct ResolvedVersion {
    pub main_class: String,
    pub libraries: Vec<Library>,
    pub game_args: Vec<Value>,
    pub jvm_args: Vec<Value>,
    pub minecraft_arguments: Option<String>,
    pub asset_index_id: String,
    pub assets: String,
    pub client_jar: PathBuf,
    pub java_major: Option<u32>,
    pub version_type: String,
    pub logging_file: Option<PathBuf>,
    pub logging_templates: Vec<String>,
}

pub fn resolve_version(dirs: &Dirs, profile_id: &str) -> Result<ResolvedVersion, String> {
    let mut chain: Vec<VersionJson> = Vec::new();
    let mut cur = profile_id.to_string();
    let mut base_id;
    loop {
        let path = dirs.version_json(&cur);
        let text = fs::read_to_string(&path).map_err(|_| {
            format!("Version files are missing for '{cur}'. Install the version again.")
        })?;
        let vj: VersionJson =
            serde_json::from_str(&text).map_err(|e| format!("Bad version json '{cur}': {e}"))?;
        let parent = vj.inherits_from.clone();
        chain.push(vj);
        if chain.len() > 6 {
            return Err("Version inheritance is too deep.".to_string());
        }
        match parent {
            Some(p) if !p.is_empty() => cur = p,
            _ => {
                base_id = cur.clone();
                break;
            }
        }
    }
    let mut iter = chain.iter().rev();
    let base = iter.next().unwrap();
    let logging_client = base.logging.as_ref().and_then(|l| l.client.as_ref());
    let mut res = ResolvedVersion {
        main_class: base.main_class.clone().unwrap_or_default(),
        libraries: base.libraries.clone().unwrap_or_default(),
        game_args: base.arguments.as_ref().map(|a| a.game.clone()).unwrap_or_default(),
        jvm_args: base.arguments.as_ref().map(|a| a.jvm.clone()).unwrap_or_default(),
        minecraft_arguments: base.minecraft_arguments.clone(),
        asset_index_id: base
            .asset_index
            .as_ref()
            .map(|a| a.id.clone())
            .filter(|s| !s.is_empty())
            .or_else(|| base.assets.clone())
            .unwrap_or_else(|| "legacy".to_string()),
        assets: base.assets.clone().unwrap_or_else(|| "legacy".to_string()),
        client_jar: dirs.version_jar(&base_id),
        java_major: base.java_version.as_ref().and_then(|j| j.major_version),
        version_type: base.kind.clone().unwrap_or_else(|| "release".to_string()),
        logging_file: logging_client
            .and_then(|l| l.file.as_ref())
            .map(|f| dirs.log_configs().join(&f.id)),
        logging_templates: logging_client
            .and_then(|l| l.argument.clone())
            .into_iter()
            .collect(),
    };
    for vj in iter {
        if let Some(mc) = &vj.main_class {
            if !mc.is_empty() {
                res.main_class = mc.clone();
            }
        }
        if let Some(libs) = &vj.libraries {
            let mut l = libs.clone();
            l.extend(res.libraries);
            res.libraries = l;
        }
        if let Some(a) = &vj.arguments {
            let mut g = a.game.clone();
            g.extend(res.game_args);
            res.game_args = g;
            let mut j = a.jvm.clone();
            j.extend(res.jvm_args);
            res.jvm_args = j;
        }
        if let Some(ma) = &vj.minecraft_arguments {
            res.minecraft_arguments = Some(ma.clone());
        }
        if let Some(jv) = &vj.java_version {
            if jv.major_version.is_some() {
                res.java_major = jv.major_version;
            }
        }
        if let Some(ai) = &vj.asset_index {
            if !ai.id.is_empty() {
                res.asset_index_id = ai.id.clone();
            }
        }
        if let Some(a) = &vj.assets {
            if !a.is_empty() {
                res.assets = a.clone();
            }
        }
        if res.logging_file.is_none() {
            if let Some(lc) = vj.logging.as_ref().and_then(|l| l.client.as_ref()) {
                if let Some(f) = &lc.file {
                    res.logging_file = Some(dirs.log_configs().join(&f.id));
                }
                if let Some(arg) = &lc.argument {
                    res.logging_templates.push(arg.clone());
                }
            }
        }
    }
    if res.main_class.is_empty() {
        return Err("The version file has no main class.".to_string());
    }
    Ok(res)
}

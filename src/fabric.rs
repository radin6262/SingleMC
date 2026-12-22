use serde_json::Value;
use std::collections::HashSet;
use std::fs;
use std::sync::mpsc::Sender;

use crate::app::Event;
use crate::http;
use crate::mojang::{self, VersionJson};
use crate::paths::Dirs;

/// Find the newest stable Fabric loader for a Minecraft version.
pub fn fetch_loader_version(
    client: &reqwest::blocking::Client,
    mc: &str,
) -> Result<String, String> {
    let url = format!("https://meta.fabricmc.net/v2/versions/loader/{mc}");
    let text = http::fetch_text(client, &url)?;
    let v: Value = serde_json::from_str(&text).map_err(|e| format!("Bad Fabric loader list: {e}"))?;
    let arr = v.as_array().ok_or("Bad Fabric loader list")?;
    let mut first: Option<String> = None;
    for item in arr {
        let loader = item.get("loader");
        let ver = loader
            .and_then(|l| l.get("version"))
            .and_then(|x| x.as_str());
        let stable = loader
            .and_then(|l| l.get("stable"))
            .and_then(|x| x.as_bool())
            .unwrap_or(false);
        if let Some(ver) = ver {
            if first.is_none() {
                first = Some(ver.to_string());
            }
            if stable {
                return Ok(ver.to_string());
            }
        }
    }
    first.ok_or_else(|| format!("No Fabric loader found for Minecraft {mc}"))
}

/// Download the Fabric profile json, its libraries, and save the profile as a
/// version next to the Vanilla ones. Returns the profile id.
pub fn install_profile(
    dirs: &Dirs,
    client: &reqwest::blocking::Client,
    mc: &str,
    loader: &str,
    tx: &Sender<Event>,
    key: &str,
) -> Result<String, String> {
    install_profile_from(dirs, client, mc, loader, tx, key, "https://meta.fabricmc.net/v2")
}

/// Same as `install_profile`, with a custom meta server (used for Quilt).
pub fn install_profile_from(
    dirs: &Dirs,
    client: &reqwest::blocking::Client,
    mc: &str,
    loader: &str,
    tx: &Sender<Event>,
    key: &str,
    meta_url: &str,
) -> Result<String, String> {
    let url = format!("{meta_url}/versions/loader/{mc}/{loader}/profile/json");
    let text = http::fetch_text(client, &url)?;
    let v: Value = serde_json::from_str(&text).map_err(|e| format!("Bad loader profile: {e}"))?;
    let id = v
        .get("id")
        .and_then(|x| x.as_str())
        .unwrap_or("")
        .to_string();
    if id.is_empty() {
        return Err("Fabric profile has no id.".to_string());
    }
    let path = dirs.version_json(&id);
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    fs::write(&path, &text).map_err(|e| e.to_string())?;

    // Download the libraries that the Fabric profile asks for.
    if let Ok(vj) = serde_json::from_str::<VersionJson>(&text) {
        if let Some(libs) = &vj.libraries {
            let mut jobs = Vec::new();
            let mut seen: HashSet<std::path::PathBuf> = HashSet::new();
            mojang::library_jobs(dirs, libs, &mut jobs, &mut seen);
            if !jobs.is_empty() {
                mojang::progress(tx, key, "Downloading Fabric libraries", 0.975);
                http::download_all(client, &jobs, 6, &|done, total| {
                    mojang::progress(
                        tx,
                        key,
                        &format!("Downloading Fabric libraries ({done}/{total})"),
                        0.975,
                    );
                })?;
            }
        }
    }
    Ok(id)
}

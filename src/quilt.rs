use serde_json::Value;
use std::sync::mpsc::Sender;

use crate::app::Event;
use crate::fabric;
use crate::http;
use crate::paths::Dirs;

pub const META_URL: &str = "https://meta.quiltmc.org/v3";

fn version_parts(v: &str) -> Vec<u64> {
    v.split(['-', '+'])
        .next()
        .unwrap_or("")
        .split('.')
        .map(|p| p.parse().unwrap_or(0))
        .collect()
}

/// True when version `a` is higher than version `b` by its numeric parts.
fn higher(a: &str, b: &str) -> bool {
    let pa = version_parts(a);
    let pb = version_parts(b);
    for i in 0..pa.len().max(pb.len()) {
        let x = pa.get(i).copied().unwrap_or(0);
        let y = pb.get(i).copied().unwrap_or(0);
        if x != y {
            return x > y;
        }
    }
    false
}

/// Find the newest Quilt loader for a Minecraft version.
/// A stable loader wins over a beta loader.
pub fn fetch_loader_version(
    client: &reqwest::blocking::Client,
    mc: &str,
) -> Result<String, String> {
    let url = format!("{META_URL}/versions/loader/{mc}");
    let text = http::fetch_text(client, &url)?;
    let v: Value = serde_json::from_str(&text).map_err(|e| format!("Bad Quilt loader list: {e}"))?;
    let arr = v.as_array().ok_or("Bad Quilt loader list")?;
    let mut stable: Option<String> = None;
    let mut any: Option<String> = None;
    for item in arr {
        let Some(ver) = item
            .get("loader")
            .and_then(|l| l.get("version"))
            .and_then(|x| x.as_str())
        else {
            continue;
        };
        let candidate = ver.to_string();
        let take_any = match &any {
            Some(cur) => higher(ver, cur),
            None => true,
        };
        if take_any {
            any = Some(candidate.clone());
        }
        if !ver.contains('-') {
            let take_stable = match &stable {
                Some(cur) => higher(ver, cur),
                None => true,
            };
            if take_stable {
                stable = Some(candidate);
            }
        }
    }
    stable
        .or(any)
        .ok_or_else(|| format!("No Quilt loader found for Minecraft {mc}"))
}

/// Download the Quilt profile json, its libraries, and save the profile as a
/// version next to the Vanilla ones. Returns the profile id.
pub fn install_profile(
    dirs: &Dirs,
    client: &reqwest::blocking::Client,
    mc: &str,
    loader: &str,
    tx: &Sender<Event>,
    key: &str,
) -> Result<String, String> {
    fabric::install_profile_from(dirs, client, mc, loader, tx, key, META_URL)
}

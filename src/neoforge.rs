use std::fs;
use std::path::Path;
use std::process::Command;
use std::sync::mpsc::Sender;

use crate::app::Event;
use crate::http;
use crate::mojang;
use crate::paths::Dirs;

pub const MAVEN_URL: &str = "https://maven.neoforged.net/releases";
const METADATA_URL: &str =
    "https://maven.neoforged.net/releases/net/neoforged/neoforge/maven-metadata.xml";

fn parse_versions(xml: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut rest = xml;
    while let Some(i) = rest.find("<version>") {
        rest = &rest[i + "<version>".len()..];
        if let Some(j) = rest.find("</version>") {
            out.push(rest[..j].trim().to_string());
            rest = &rest[j + "</version>".len()..];
        } else {
            break;
        }
    }
    out
}

/// NeoForge versions start with the Minecraft version without the leading "1.".
/// For example: 1.21.1 -> 21.1.*, 26.4.1 -> 26.4.1.*.
pub fn version_prefix(mc: &str) -> String {
    let base = mc.strip_prefix("1.").unwrap_or(mc);
    format!("{base}.")
}

/// Find the newest NeoForge version for a Minecraft version.
/// A stable version wins over a beta version.
pub fn fetch_latest(client: &reqwest::blocking::Client, mc: &str) -> Result<String, String> {
    let text = http::fetch_text(client, METADATA_URL)?;
    let prefix = version_prefix(mc);
    let mut stable: Option<String> = None;
    let mut any: Option<String> = None;
    for v in parse_versions(&text) {
        if !v.starts_with(&prefix) {
            continue;
        }
        if !v.contains('-') {
            stable = Some(v.clone());
        }
        any = Some(v);
    }
    stable
        .or(any)
        .ok_or_else(|| format!("No NeoForge version was found for Minecraft {mc}."))
}

pub fn profile_id(version: &str) -> String {
    format!("neoforge-{version}")
}

pub fn installer_url(version: &str) -> String {
    format!(
        "{MAVEN_URL}/net/neoforged/neoforge/{version}/neoforge-{version}-installer.jar"
    )
}

/// Install NeoForge into the shared data folder with the official installer.
/// The installer writes `libraries/` and `versions/neoforge-<version>/` there.
pub fn install(
    dirs: &Dirs,
    java_path: &str,
    version: &str,
    tx: &Sender<Event>,
    key: &str,
    base: f32,
    scale: f32,
) -> Result<(), String> {
    let p = |status: &str, f: f32| {
        mojang::progress(tx, key, status, base + scale * f.clamp(0.0, 1.0))
    };
    if java_path.is_empty() || !Path::new(java_path).is_file() {
        return Err("NeoForge needs Java 21 or newer. Set the Java path in Settings.".to_string());
    }
    let client = http::client()?;
    let installer = dirs
        .meta
        .join(format!("neoforge-{version}-installer.jar"));
    p("Downloading NeoForge installer", 0.02);
    http::download_one(
        &client,
        &http::Job {
            url: installer_url(version),
            dest: installer.clone(),
            sha1: None,
        },
    )?;

    // The official installer expects a launcher profile file.
    let profiles = dirs.data.join("launcher_profiles.json");
    if !profiles.exists() {
        fs::write(&profiles, "{\"profiles\":{}}").map_err(|e| e.to_string())?;
    }

    p("Running NeoForge installer (this can take a minute)", 0.2);
    let mut cmd = Command::new(java_path);
    cmd.arg("-jar")
        .arg(&installer)
        .arg("--install-client")
        .arg(&dirs.data)
        .current_dir(&dirs.data)
        .stdin(std::process::Stdio::null());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x08000000);
    }
    let out = cmd
        .output()
        .map_err(|e| format!("Cannot start the NeoForge installer: {e}"))?;
    let _ = fs::remove_file(&installer);

    if !out.status.success() {
        let text = format!(
            "{}{}",
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        );
        let lines: Vec<&str> = text.lines().rev().take(6).collect();
        let lines: Vec<&str> = lines.into_iter().rev().collect();
        return Err(format!(
            "NeoForge installer failed: {}",
            lines.join(" | ")
        ));
    }

    let id = profile_id(version);
    if !dirs.version_json(&id).is_file() {
        return Err(format!(
            "The NeoForge installer finished, but version {id} is missing."
        ));
    }
    p("NeoForge installed", 1.0);
    Ok(())
}

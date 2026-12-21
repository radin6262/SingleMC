use std::collections::HashMap;
use std::fs;
use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::mpsc::Sender;

use crate::accounts::offline_uuid;
use crate::app::Event;
use crate::instances::Instance;
use crate::mojang::{
    self, is_native_jar, library_rel_path, maven_to_path, os_name, rules_allow, Library, Rule,
    VersionJson,
};
use crate::paths::Dirs;
use crate::settings::Settings;

pub struct LaunchRequest<'a> {
    pub instance: &'a Instance,
    pub username: &'a str,
    pub settings: &'a Settings,
    pub dirs: &'a Dirs,
    pub java_path: &'a str,
    pub java_major: Option<u32>,
}

fn expand(value: &serde_json::Value, subs: &HashMap<&str, String>) -> Vec<String> {
    let allowed = match value.get("rules") {
        Some(rules) => {
            let r: Vec<Rule> = serde_json::from_value(rules.clone()).unwrap_or_default();
            rules_allow(&Some(r))
        }
        None => true,
    };
    if !allowed {
        return Vec::new();
    }
    let mut out = Vec::new();
    match value {
        serde_json::Value::String(s) => out.push(subst(s, subs)),
        serde_json::Value::Object(_) => match value.get("value") {
            Some(serde_json::Value::String(s)) => out.push(subst(s, subs)),
            Some(serde_json::Value::Array(arr)) => {
                for x in arr {
                    if let Some(s) = x.as_str() {
                        out.push(subst(s, subs));
                    }
                }
            }
            _ => {}
        },
        _ => {}
    }
    out
}

fn subst(s: &str, subs: &HashMap<&str, String>) -> String {
    let mut out = s.to_string();
    for (k, v) in subs {
        out = out.replace(&format!("${{{k}}}"), v);
    }
    out
}

/// Split a command line string. Supports single and double quotes.
pub fn split_args(s: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut quote: Option<char> = None;
    for c in s.chars() {
        match quote {
            Some(q) => {
                if c == q {
                    quote = None;
                } else {
                    cur.push(c);
                }
            }
            None => {
                if c == '"' || c == '\'' {
                    quote = Some(c);
                } else if c.is_whitespace() {
                    if !cur.is_empty() {
                        out.push(std::mem::take(&mut cur));
                    }
                } else {
                    cur.push(c);
                }
            }
        }
    }
    if !cur.is_empty() {
        out.push(cur);
    }
    out
}

/// Extract all native libraries (.dll / .so / .dylib) into the natives folder.
fn extract_natives(dirs: &Dirs, libs: &[Library], natives_dir: &Path) -> Result<(), String> {
    fs::create_dir_all(natives_dir).map_err(|e| format!("Cannot create natives folder: {e}"))?;
    for lib in libs {
        if !rules_allow(&lib.rules) {
            continue;
        }
        let mut jars: Vec<(PathBuf, Vec<String>)> = Vec::new();
        if let Some(natives) = &lib.natives {
            if let Some(tpl) = natives.get(os_name()) {
                let bits = if cfg!(target_pointer_width = "32") { "32" } else { "64" };
                let classifier = tpl.replace("${arch}", bits);
                let rel = lib
                    .downloads
                    .as_ref()
                    .and_then(|d| d.classifiers.as_ref())
                    .and_then(|c| c.get(&classifier))
                    .and_then(|a| a.path.clone())
                    .filter(|p| !p.is_empty())
                    .unwrap_or_else(|| maven_to_path(&format!("{}:{}", lib.name, classifier)));
                let excludes = lib
                    .extract
                    .as_ref()
                    .map(|e| e.exclude.clone())
                    .unwrap_or_default();
                jars.push((dirs.libraries.join(rel), excludes));
            }
        } else if is_native_jar(lib) {
            if let Some(rel) = library_rel_path(lib) {
                let excludes = lib
                    .extract
                    .as_ref()
                    .map(|e| e.exclude.clone())
                    .unwrap_or_default();
                jars.push((dirs.libraries.join(rel), excludes));
            }
        }
        for (jar, excludes) in jars {
            if !jar.is_file() {
                continue;
            }
            let file = fs::File::open(&jar).map_err(|e| e.to_string())?;
            let mut zip = zip::ZipArchive::new(file)
                .map_err(|e| format!("Bad native jar {}: {e}", jar.display()))?;
            for i in 0..zip.len() {
                let mut entry = zip.by_index(i).map_err(|e| e.to_string())?;
                if entry.is_dir() {
                    continue;
                }
                let raw = entry.name().to_string();
                if raw.starts_with("META-INF/") {
                    continue;
                }
                if excludes.iter().any(|ex| raw.starts_with(ex.as_str())) {
                    continue;
                }
                let fname = raw.rsplit(['/', '\\']).next().unwrap_or("").to_string();
                if fname.is_empty() || !is_native_ext(&fname) {
                    continue;
                }
                let dest = natives_dir.join(&fname);
                let mut out = fs::File::create(&dest)
                    .map_err(|e| format!("Cannot write {}: {e}", dest.display()))?;
                std::io::copy(&mut entry, &mut out).map_err(|e| e.to_string())?;
            }
        }
    }
    Ok(())
}

fn is_native_ext(name: &str) -> bool {
    let l = name.to_lowercase();
    l.ends_with(".dll") || l.ends_with(".so") || l.ends_with(".dylib") || l.ends_with(".jnilib")
}

pub fn build_args(req: &LaunchRequest<'_>) -> Result<Vec<String>, String> {
    let dirs = req.dirs;
    let inst = req.instance;
    let profile_id = inst.profile_id();
    if inst.mc_version.is_empty() {
        return Err("This instance has no Minecraft version. Set one in Instance Settings.".into());
    }
    let res = mojang::resolve_version(dirs, &profile_id)?;
    if !res.client_jar.is_file() {
        return Err("The version files are not installed. Run Install or repair in Instance Settings.".into());
    }
    // Make sure the mod loader profile json exists too.
    if (inst.is_fabric() || inst.is_neoforge()) && !dirs.version_json(&profile_id).is_file() {
        return Err(format!(
            "Mod loader profile {profile_id} is missing. Install the version again."
        ));
    }

    let natives = inst.natives_dir();
    extract_natives(dirs, &res.libraries, &natives)?;

    let mut cp_parts: Vec<String> = Vec::new();
    for lib in &res.libraries {
        if !rules_allow(&lib.rules) {
            continue;
        }
        if let Some(rel) = library_rel_path(lib) {
            cp_parts.push(dirs.libraries.join(rel).to_string_lossy().to_string());
        }
    }
    cp_parts.push(res.client_jar.to_string_lossy().to_string());
    let sep = if cfg!(windows) { ";" } else { ":" };
    let classpath = cp_parts.join(sep);

    let game_dir = inst.minecraft_dir();
    fs::create_dir_all(&game_dir).map_err(|e| format!("Cannot create game folder: {e}"))?;

    let uuid = offline_uuid(req.username);
    let mut subs: HashMap<&str, String> = HashMap::new();
    let s_natives = natives.to_string_lossy().to_string();
    let s_game_dir = game_dir.to_string_lossy().to_string();
    let s_assets = dirs.assets.to_string_lossy().to_string();
    let s_libs = dirs.libraries.to_string_lossy().to_string();
    let s_launcher_version = env!("CARGO_PKG_VERSION").to_string();
    let s_version_type = res.version_type.clone();
    subs.insert("natives_directory", s_natives.clone());
    subs.insert("launcher_name", "SingleMC".to_string());
    subs.insert("launcher_version", s_launcher_version);
    subs.insert("classpath", classpath.clone());
    subs.insert("classpath_separator", sep.to_string());
    subs.insert("library_directory", s_libs);
    subs.insert("version_name", profile_id.clone());
    subs.insert("auth_player_name", req.username.to_string());
    subs.insert("auth_uuid", uuid);
    subs.insert("auth_access_token", "0".to_string());
    subs.insert("auth_session", "token:0:00000000-0000-0000-0000-000000000000".to_string());
    subs.insert("auth_xuid", "0".to_string());
    subs.insert("clientid", "0".to_string());
    subs.insert("user_type", "legacy".to_string());
    subs.insert("user_properties", "{}".to_string());
    subs.insert("version_type", s_version_type);
    subs.insert("game_directory", s_game_dir.clone());
    subs.insert("game_assets", s_assets.clone());
    subs.insert("assets_root", s_assets);
    subs.insert("assets_index_name", res.asset_index_id.clone());

    let mut args: Vec<String> = Vec::new();
    let min_mem = if inst.min_mem > 0 { inst.min_mem } else { req.settings.min_mem_mb };
    let max_mem = if inst.max_mem > 0 { inst.max_mem } else { req.settings.max_mem_mb };
    args.push(format!("-Xms{min_mem}M"));
    args.push(format!("-Xmx{max_mem}M"));

    if !res.jvm_args.is_empty() {
        for v in &res.jvm_args {
            args.extend(expand(v, &subs));
        }
    }
    if !args.iter().any(|a| a.contains("-Djava.library.path=")) {
        args.push(format!("-Djava.library.path={s_natives}"));
    }
    let has_cp = args
        .iter()
        .any(|a| a == "-cp" || a == "-classpath" || a.starts_with("--class-path"));
    if !has_cp {
        args.push("-cp".to_string());
        args.push(classpath.clone());
    }
    // Log4j config from the version file (if present).
    if let Some(log_file) = &res.logging_file {
        if log_file.is_file() {
            for tpl in &res.logging_templates {
                args.push(tpl.replace("${path}", &log_file.to_string_lossy()));
                break;
            }
        }
    }
    // User JVM arguments.
    let user_jvm = if !inst.jvm_args.trim().is_empty() {
        inst.jvm_args.as_str()
    } else {
        req.settings.jvm_args.as_str()
    };
    for a in split_args(user_jvm) {
        args.push(a);
    }

    args.push(res.main_class.clone());

    // Game arguments.
    if !res.game_args.is_empty() {
        for v in &res.game_args {
            args.extend(expand(v, &subs));
        }
    } else if let Some(legacy) = &res.minecraft_arguments {
        for token in legacy.split_whitespace() {
            args.push(subst(token, &subs));
        }
    } else {
        return Err("The version file has no game arguments.".into());
    }
    // Offline account fields, if the version did not ask for them.
    let has_username = args.iter().any(|a| a == "--username");
    let has_uuid = args.iter().any(|a| a == "--uuid");
    let has_token = args.iter().any(|a| a == "--accessToken");
    let has_user_type = args.iter().any(|a| a == "--userType");
    let has_game_dir = args.iter().any(|a| a == "--gameDir");
    let has_assets_dir = args.iter().any(|a| a == "--assetsDir");
    if !has_username {
        args.push("--username".into());
        args.push(req.username.to_string());
    }
    if !has_uuid {
        args.push("--uuid".into());
        args.push(subs["auth_uuid"].clone());
    }
    if !has_token {
        args.push("--accessToken".into());
        args.push("0".into());
    }
    if !has_user_type {
        args.push("--userType".into());
        args.push("legacy".into());
    }
    if !has_game_dir {
        args.push("--gameDir".into());
        args.push(s_game_dir.clone());
    }
    if !has_assets_dir {
        args.push("--assetsDir".into());
        args.push(dirs.assets.to_string_lossy().to_string());
    }

    // Instance game arguments and window size.
    for a in split_args(&inst.game_args) {
        args.push(a);
    }
    if inst.win_width > 0 && inst.win_height > 0 {
        args.push("--width".into());
        args.push(inst.win_width.to_string());
        args.push("--height".into());
        args.push(inst.win_height.to_string());
    }

    Ok(args)
}

/// Start the game. Returns the process id.
pub fn launch(
    req: &LaunchRequest<'_>,
    tx: Sender<Event>,
    key: String,
) -> Result<u32, String> {
    let args = build_args(req)?;
    let mut cmd = Command::new(req.java_path);
    cmd.args(&args)
        .current_dir(req.instance.minecraft_dir())
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x08000000);
    }
    let mut child = cmd
        .spawn()
        .map_err(|e| format!("Cannot start Java ({}): {e}", req.java_path))?;
    let pid = child.id();

    if let Some(stdout) = child.stdout.take() {
        let tx = tx.clone();
        let key = key.clone();
        std::thread::spawn(move || {
            let reader = BufReader::new(stdout);
            for line in reader.lines().map_while(|l| l.ok()) {
                let _ = tx.send(Event::Log { key: key.clone(), line });
            }
        });
    }
    if let Some(stderr) = child.stderr.take() {
        let tx = tx.clone();
        let key = key.clone();
        std::thread::spawn(move || {
            let reader = BufReader::new(stderr);
            for line in reader.lines().map_while(|l| l.ok()) {
                let _ = tx.send(Event::Log { key: key.clone(), line });
            }
        });
    }
    std::thread::spawn(move || {
        let mut c = child;
        let code = c.wait().ok().and_then(|s| s.code());
        let _ = tx.send(Event::Exited { key, code });
    });
    Ok(pid)
}

/// Force stop a running instance.
pub fn kill(pid: u32) -> Result<(), String> {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        let mut cmd = Command::new("taskkill");
        cmd.args(["/PID", &pid.to_string(), "/T", "/F"]);
        cmd.creation_flags(0x08000000);
        let status = cmd.status().map_err(|e| e.to_string())?;
        if !status.success() {
            return Err("taskkill failed.".to_string());
        }
        Ok(())
    }
    #[cfg(not(windows))]
    {
        let status = Command::new("kill")
            .args(["-9", &pid.to_string()])
            .status()
            .map_err(|e| e.to_string())?;
        if !status.success() {
            return Err("kill failed.".to_string());
        }
        Ok(())
    }
}

/// Small helper used by the UI: check if java can be found.
pub fn java_matches(path: &str) -> bool {
    let p = Path::new(path);
    p.is_file()
}

// Keep the imported VersionJson type used by doc links in some builds.
#[allow(dead_code)]
fn _type_anchor(_: Option<VersionJson>) {}

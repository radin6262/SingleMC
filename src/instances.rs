use serde_json::{json, Value};
use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};

/// Mod loader selection for an instance.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LoaderKind {
    Vanilla,
    Fabric,
    Quilt,
    NeoForge,
}

impl LoaderKind {
    pub fn label(self) -> &'static str {
        match self {
            LoaderKind::Vanilla => "Vanilla",
            LoaderKind::Fabric => "Fabric",
            LoaderKind::Quilt => "Quilt",
            LoaderKind::NeoForge => "NeoForge",
        }
    }
}

/// One instance. Stored as a MultiMC-style folder:
/// `<instances>/<key>/instance.cfg`, `mmc-pack.json` and `.minecraft/`.
#[derive(Clone, Debug)]
pub struct Instance {
    pub key: String,
    pub dir: PathBuf,
    pub name: String,
    pub group: String,
    pub icon: String,
    pub mc_version: String,
    /// Empty for Vanilla. Holds the Fabric loader version otherwise.
    pub fabric_loader: String,
    /// Empty unless the instance uses Quilt.
    pub quilt_loader: String,
    /// Empty unless the instance uses NeoForge.
    pub neoforge_version: String,
    pub jvm_args: String,
    pub game_args: String,
    /// Empty = use the global Java.
    pub java_path: String,
    /// 0 = use the global memory value.
    pub min_mem: u32,
    pub max_mem: u32,
    /// 0 = default window size.
    pub win_width: u32,
    pub win_height: u32,
}

impl Instance {
    pub fn minecraft_dir(&self) -> PathBuf {
        self.dir.join(".minecraft")
    }

    pub fn saves_dir(&self) -> PathBuf {
        self.minecraft_dir().join("saves")
    }

    pub fn natives_dir(&self) -> PathBuf {
        self.dir.join("natives")
    }

    pub fn is_fabric(&self) -> bool {
        !self.fabric_loader.is_empty()
    }

    pub fn is_quilt(&self) -> bool {
        !self.quilt_loader.is_empty()
    }

    pub fn is_neoforge(&self) -> bool {
        !self.neoforge_version.is_empty()
    }

    /// True when the instance can load mods.
    pub fn is_modded(&self) -> bool {
        self.is_fabric() || self.is_quilt() || self.is_neoforge()
    }

    pub fn loader(&self) -> LoaderKind {
        if self.is_fabric() {
            LoaderKind::Fabric
        } else if self.is_quilt() {
            LoaderKind::Quilt
        } else if self.is_neoforge() {
            LoaderKind::NeoForge
        } else {
            LoaderKind::Vanilla
        }
    }

    pub fn version_summary(&self) -> String {
        if self.mc_version.is_empty() {
            return "Version not selected".to_string();
        }
        if self.is_fabric() {
            format!("Minecraft {}  |  Fabric loader {}", self.mc_version, self.fabric_loader)
        } else if self.is_quilt() {
            format!("Minecraft {}  |  Quilt loader {}", self.mc_version, self.quilt_loader)
        } else if self.is_neoforge() {
            format!("Minecraft {}  |  NeoForge {}", self.mc_version, self.neoforge_version)
        } else {
            format!("Minecraft {}", self.mc_version)
        }
    }

    /// Version id of the profile to launch.
    pub fn profile_id(&self) -> String {
        if self.is_fabric() {
            format!("fabric-loader-{}-{}", self.fabric_loader, self.mc_version)
        } else if self.is_quilt() {
            format!("quilt-loader-{}-{}", self.quilt_loader, self.mc_version)
        } else if self.is_neoforge() {
            format!("neoforge-{}", self.neoforge_version)
        } else {
            self.mc_version.clone()
        }
    }

    pub fn load(dir: &Path) -> Option<Instance> {
        let cfg = fs::read_to_string(dir.join("instance.cfg")).ok()?;
        let map: HashMap<String, String> = parse_cfg(&cfg).into_iter().collect();
        let key = dir.file_name()?.to_string_lossy().to_string();
        let mut inst = Instance {
            key: key.clone(),
            dir: dir.to_path_buf(),
            name: map.get("name").cloned().unwrap_or(key),
            group: map.get("group").cloned().unwrap_or_default(),
            icon: map.get("iconKey").cloned().unwrap_or_else(|| "default".to_string()),
            mc_version: String::new(),
            fabric_loader: String::new(),
            quilt_loader: String::new(),
            neoforge_version: String::new(),
            jvm_args: map.get("JvmArgs").cloned().unwrap_or_default(),
            game_args: map.get("GameArgs").cloned().unwrap_or_default(),
            java_path: String::new(),
            min_mem: 0,
            max_mem: 0,
            win_width: 0,
            win_height: 0,
        };
        if is_true(map.get("OverrideJava")) {
            inst.java_path = map.get("JavaPath").cloned().unwrap_or_default();
        }
        if is_true(map.get("OverrideMemory")) {
            inst.min_mem = map.get("MinMemAlloc").and_then(|s| s.parse().ok()).unwrap_or(0);
            inst.max_mem = map.get("MaxMemAlloc").and_then(|s| s.parse().ok()).unwrap_or(0);
        }
        if is_true(map.get("OverrideWindow")) {
            inst.win_width = map.get("MinecraftWinWidth").and_then(|s| s.parse().ok()).unwrap_or(0);
            inst.win_height = map.get("MinecraftWinHeight").and_then(|s| s.parse().ok()).unwrap_or(0);
        }
        if let Ok(text) = fs::read_to_string(dir.join("mmc-pack.json")) {
            if let Ok(v) = serde_json::from_str::<Value>(&text) {
                if let Some(arr) = v.get("components").and_then(|c| c.as_array()) {
                    for c in arr {
                        let uid = c.get("uid").and_then(|x| x.as_str()).unwrap_or("");
                        let ver = c.get("version").and_then(|x| x.as_str()).unwrap_or("");
                        match uid {
                            "net.minecraft" => inst.mc_version = ver.to_string(),
                            "net.fabricmc.fabric-loader" => inst.fabric_loader = ver.to_string(),
                            "org.quiltmc.quilt-loader" => inst.quilt_loader = ver.to_string(),
                            "net.neoforged" => inst.neoforge_version = ver.to_string(),
                            _ => {}
                        }
                    }
                }
            }
        }
        Some(inst)
    }

    pub fn save(&self) -> Result<(), String> {
        fs::create_dir_all(&self.dir).map_err(|e| e.to_string())?;
        fs::create_dir_all(self.minecraft_dir()).map_err(|e| e.to_string())?;

        let mut out = String::new();
        out.push_str("InstanceType=OneSix\n");
        out.push_str(&format!("name={}\n", self.name));
        out.push_str(&format!("iconKey={}\n", self.icon));
        if !self.group.is_empty() {
            out.push_str(&format!("group={}\n", self.group));
        }
        out.push_str(&format!(
            "OverrideJava={}\n",
            if self.java_path.is_empty() { "false" } else { "true" }
        ));
        if !self.java_path.is_empty() {
            out.push_str(&format!("JavaPath={}\n", self.java_path));
        }
        let mem = self.min_mem > 0 || self.max_mem > 0;
        out.push_str(&format!("OverrideMemory={}\n", if mem { "true" } else { "false" }));
        if mem {
            out.push_str(&format!("MinMemAlloc={}\n", self.min_mem));
            out.push_str(&format!("MaxMemAlloc={}\n", self.max_mem));
        }
        if !self.jvm_args.is_empty() {
            out.push_str(&format!("JvmArgs={}\n", self.jvm_args));
        }
        if !self.game_args.is_empty() {
            out.push_str(&format!("GameArgs={}\n", self.game_args));
        }
        if self.win_width > 0 && self.win_height > 0 {
            out.push_str("OverrideWindow=true\n");
            out.push_str(&format!("MinecraftWinWidth={}\n", self.win_width));
            out.push_str(&format!("MinecraftWinHeight={}\n", self.win_height));
        }
        fs::write(self.dir.join("instance.cfg"), out).map_err(|e| e.to_string())?;

        let mut components = vec![json!({
            "uid": "net.minecraft",
            "version": self.mc_version,
            "important": true
        })];
        if self.is_fabric() {
            components.push(json!({
                "uid": "net.fabricmc.fabric-loader",
                "version": self.fabric_loader
            }));
        }
        if self.is_quilt() {
            components.push(json!({
                "uid": "org.quiltmc.quilt-loader",
                "version": self.quilt_loader
            }));
        }
        if self.is_neoforge() {
            components.push(json!({
                "uid": "net.neoforged",
                "version": self.neoforge_version
            }));
        }
        let pack = json!({ "formatVersion": 1, "components": components });
        let text = serde_json::to_string_pretty(&pack).map_err(|e| e.to_string())?;
        fs::write(self.dir.join("mmc-pack.json"), text).map_err(|e| e.to_string())?;
        Ok(())
    }
}

fn is_true(v: Option<&String>) -> bool {
    matches!(v.map(|s| s.as_str()), Some("true") | Some("True") | Some("1"))
}

fn parse_cfg(text: &str) -> Vec<(String, String)> {
    text.lines()
        .filter_map(|l| {
            let l = l.trim();
            if l.is_empty() || l.starts_with('#') {
                return None;
            }
            l.split_once('=').map(|(k, v)| (k.trim().to_string(), v.trim().to_string()))
        })
        .collect()
}

/// Turn a display name into a safe folder name.
pub fn sanitize_dir_name(name: &str) -> String {
    let mut s: String = name
        .chars()
        .map(|c| {
            if c.is_control() || "<>:\"/\\|?*".contains(c) {
                '_'
            } else {
                c
            }
        })
        .collect();
    s = s.trim().trim_end_matches('.').to_string();
    if s.is_empty() {
        s = "instance".to_string();
    }
    let reserved = [
        "CON", "PRN", "AUX", "NUL", "COM1", "COM2", "COM3", "COM4", "COM5", "COM6", "COM7", "COM8", "COM9",
        "LPT1", "LPT2", "LPT3", "LPT4", "LPT5", "LPT6", "LPT7", "LPT8", "LPT9",
    ];
    if reserved.iter().any(|r| r.eq_ignore_ascii_case(&s)) {
        s.push('_');
    }
    s
}

pub fn unique_key(instances_dir: &Path, base: &str, exclude: Option<&str>) -> String {
    let mut k = base.to_string();
    let mut n = 1;
    while exclude != Some(k.as_str()) && instances_dir.join(&k).exists() {
        n += 1;
        k = format!("{base} ({n})");
    }
    k
}

pub fn create_instance(
    instances_dir: &Path,
    name: &str,
    group: &str,
    icon: &str,
) -> Result<Instance, String> {
    let key = unique_key(instances_dir, &sanitize_dir_name(name), None);
    let dir = instances_dir.join(&key);
    let inst = Instance {
        key,
        dir,
        name: name.to_string(),
        group: group.to_string(),
        icon: icon.to_string(),
        mc_version: String::new(),
        fabric_loader: String::new(),
        quilt_loader: String::new(),
        neoforge_version: String::new(),
        jvm_args: String::new(),
        game_args: String::new(),
        java_path: String::new(),
        min_mem: 0,
        max_mem: 0,
        win_width: 0,
        win_height: 0,
    };
    inst.save()?;
    Ok(inst)
}

pub fn load_all(instances_dir: &Path) -> Vec<Instance> {
    let mut out = Vec::new();
    if let Ok(rd) = fs::read_dir(instances_dir) {
        for e in rd.flatten() {
            let p = e.path();
            if p.is_dir() {
                if let Some(inst) = Instance::load(&p) {
                    out.push(inst);
                }
            }
        }
    }
    sort_instances(&mut out);
    out
}

pub fn sort_instances(list: &mut [Instance]) {
    list.sort_by(|a, b| {
        a.group
            .to_lowercase()
            .cmp(&b.group.to_lowercase())
            .then(a.name.to_lowercase().cmp(&b.name.to_lowercase()))
    });
}

/// Copy an instance folder to a new key.
pub fn copy_dir_all(src: &Path, dst: &Path) -> std::io::Result<()> {
    fs::create_dir_all(dst)?;
    for entry in fs::read_dir(src)? {
        let entry = entry?;
        let ty = entry.file_type()?;
        let to = dst.join(entry.file_name());
        if ty.is_dir() {
            copy_dir_all(&entry.path(), &to)?;
        } else {
            fs::copy(entry.path(), &to)?;
        }
    }
    Ok(())
}

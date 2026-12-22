use std::collections::{HashMap, HashSet, VecDeque};
use std::fs::{self, File, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver, Sender};
use std::time::{Duration, SystemTime};

use eframe::egui;
use egui::Color32;

use crate::accounts::Accounts;
use crate::curseforge;
use crate::fabric;
use crate::http;
use crate::instances::{self, Instance, LoaderKind};
use crate::java::{self, DetectedJava};
use crate::launch::{self, LaunchRequest};
use crate::modpack;
use crate::modrinth;
use crate::mojang::{self, VersionManifest};
use crate::neoforge;
use crate::quilt;
use crate::paths::Dirs;
use crate::settings::Settings;
use crate::ui;

pub enum Event {
    InstallProgress { key: String, status: String, frac: f32 },
    InstallDone { key: String, result: Result<(), String> },
    Log { key: String, line: String },
    Exited { key: String, code: Option<i32> },
    Manifest(Result<VersionManifest, String>),
    Javas(Vec<DetectedJava>),
    ModSearch { seq: u64, result: Result<modrinth::SearchResponse, String> },
    ModVersions { project_id: String, result: Result<Vec<modrinth::ModVersion>, String> },
    ModProgress { project_id: String, status: String, frac: f32 },
    ModIcon { url: String, result: Result<Vec<u8>, String> },
    ModInstall { project_id: String, key: String, result: Result<(String, Vec<String>), String> },
    PackReady { project_id: String, path: PathBuf, result: Result<(), String> },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ExploreKind {
    Mod,
    Modpack,
    ResourcePack,
    ShaderPack,
}

impl ExploreKind {
    pub fn label(self) -> &'static str {
        match self {
            ExploreKind::Mod => "Mods",
            ExploreKind::Modpack => "ModPacks",
            ExploreKind::ResourcePack => "Resource Packs",
            ExploreKind::ShaderPack => "Shader Packs",
        }
    }

    pub fn plural(self) -> &'static str {
        match self {
            ExploreKind::Mod => "mods",
            ExploreKind::Modpack => "modpacks",
            ExploreKind::ResourcePack => "resource packs",
            ExploreKind::ShaderPack => "shader packs",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ExploreSource {
    Modrinth,
    CurseForge,
}

impl ExploreSource {
    pub fn label(self) -> &'static str {
        match self {
            ExploreSource::Modrinth => "Modrinth",
            ExploreSource::CurseForge => "CurseForge",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PackKind {
    Modrinth,
    CurseForge,
}

#[derive(Clone, Debug)]
pub struct OpenProject {
    pub hit: modrinth::SearchHit,
    pub loader: String,
    pub mc: String,
    pub versions: Vec<modrinth::ModVersion>,
    pub loading: bool,
    pub error: Option<String>,
}

#[derive(Clone, Debug)]
pub struct ExploreState {
    pub mode: ExploreKind,
    pub source: ExploreSource,
    pub query: String,
    pub target: Option<String>,
    pub seq: u64,
    pub results: Vec<modrinth::SearchHit>,
    pub total: u64,
    pub loading: bool,
    pub error: Option<String>,
    pub searched: bool,
    pub open: Option<OpenProject>,
    /// (project id, version id) of the running mod download.
    pub installing: Option<(String, String)>,
    pub install_title: String,
    pub install_status: String,
    pub install_frac: f32,
}

impl Default for ExploreState {
    fn default() -> Self {
        ExploreState {
            mode: ExploreKind::Mod,
            source: ExploreSource::Modrinth,
            query: String::new(),
            target: None,
            seq: 0,
            results: Vec::new(),
            total: 0,
            loading: false,
            error: None,
            searched: false,
            open: None,
            installing: None,
            install_title: String::new(),
            install_status: String::new(),
            install_frac: 0.0,
        }
    }
}

#[derive(Clone, Debug)]
pub struct InstallState {
    pub status: String,
    pub frac: f32,
    pub error: Option<String>,
}

impl InstallState {
    pub fn active(&self) -> bool {
        self.error.is_none()
    }
}

#[derive(Clone, Debug)]
pub struct LogLine {
    pub text: String,
    pub color: Option<Color32>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VersionTab {
    Release,
    Snapshot,
    Old,
    All,
}

#[derive(Clone, Debug)]
pub struct CreateDialog {
    pub name: String,
    pub group: String,
    pub icon: String,
    pub query: String,
    pub version: String,
    pub loader: LoaderKind,
    pub version_tab: VersionTab,
}

#[derive(Clone, Debug)]
pub struct ModpackDialog {
    pub kind: PackKind,
    pub path: PathBuf,
    pub name: String,
    pub mc_version: String,
    pub loader: LoaderKind,
    pub loader_version: String,
    pub files: usize,
    /// Overrides folder name inside a CurseForge modpack zip.
    pub overrides: String,
}

#[derive(Clone, Debug)]
pub struct InstanceSettingsDialog {
    pub key: String,
    pub edit: Instance,
    pub tab: usize,
    /// Target version for the Version tab.
    pub mc_version: String,
    pub loader: LoaderKind,
    /// True when "Install / Repair Version" was clicked in the Version tab.
    pub apply_version: bool,
}

#[derive(Clone, Debug)]
pub struct ModFileDialog {
    pub kind: ExploreKind,
    pub source: ExploreSource,
    pub project_id: String,
    pub title: String,
    pub version: modrinth::ModVersion,
    pub file_idx: usize,
    pub filename: String,
    pub focused_once: bool,
}

#[derive(Clone, Debug)]
pub enum Dialog {
    None,
    Create(CreateDialog),
    ModFile(ModFileDialog),
    Modpack(ModpackDialog),
    GlobalSettings(Settings),
    Accounts { input: String, editing: Option<String>, error: Option<String> },
    InstanceSettings(InstanceSettingsDialog),
    Delete { key: String },
    DeleteWorld { key: String, name: String, dir: PathBuf },
    CrashReport { key: String, title: String, dir: PathBuf, text: String },
}

#[derive(Clone, Debug)]
pub enum Action {
    Select(String),
    Launch(String),
    Kill(String),
    OpenFolder(String),
    Settings(String),
    Copy(String),
    Delete(String),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ViewMode {
    Cards,
    List,
}

#[derive(Clone, Debug)]
pub struct WorldEntry {
    pub folder: String,
    pub dir: PathBuf,
}

pub struct App {
    pub dirs: Dirs,
    pub settings: Settings,
    pub accounts: Accounts,
    pub instances: Vec<Instance>,
    pub selected: Option<String>,
    pub recent: Vec<String>,
    pub view_mode: ViewMode,
    pub logs: HashMap<String, VecDeque<LogLine>>,
    pub log_files: HashMap<String, File>,
    pub running: HashMap<String, u32>,
    /// Start time of each running game, used to find new crash reports.
    pub launched_at: HashMap<String, SystemTime>,
    pub installs: HashMap<String, InstallState>,
    pub manifest: Option<VersionManifest>,
    pub manifest_loading: bool,
    pub javas: Vec<DetectedJava>,
    pub javas_loaded: bool,
    pub dialog: Dialog,
    pub status: String,
    pub tab: usize,
    pub ctx: egui::Context,
    pub icons: HashMap<String, egui::TextureHandle>,
    pub icon_reqs: HashSet<String>,
    pub icon_failed: HashSet<String>,
    pub worlds: Vec<WorldEntry>,
    pub worlds_for: Option<String>,
    pub mods: Vec<modrinth::ModListEntry>,
    pub mods_for: Option<String>,
    pub explore_open: bool,
    pub explore: ExploreState,
    pub tx: Sender<Event>,
    pub rx: Receiver<Event>,
}

impl App {
    pub fn new(cc: &eframe::CreationContext<'_>) -> App {
        ui::setup_style(&cc.egui_ctx);

        let dirs = Dirs::new();
        let settings = Settings::load(&dirs.data);
        let mut accounts = Accounts::load(&dirs.data);
        if accounts.list.is_empty() {
            accounts.add_offline("Player");
            accounts.save(&dirs.data);
        }
        let instances = instances::load_all(&dirs.instances);
        let selected: Option<String> = None;
        let (tx, rx) = mpsc::channel();
        let manifest = mojang::load_cached_manifest(&dirs);
        let manifest_loading = manifest.is_none();

        let mut app = App {
            dirs,
            settings,
            accounts,
            instances,
            selected,
            recent: Vec::new(),
            view_mode: ViewMode::Cards,
            logs: HashMap::new(),
            log_files: HashMap::new(),
            running: HashMap::new(),
            launched_at: HashMap::new(),
            installs: HashMap::new(),
            manifest,
            manifest_loading,
            javas: Vec::new(),
            javas_loaded: false,
            dialog: Dialog::None,
            status: "Ready".to_string(),
            tab: 0,
            ctx: cc.egui_ctx.clone(),
            icons: HashMap::new(),
            icon_reqs: HashSet::new(),
            icon_failed: HashSet::new(),
            worlds: Vec::new(),
            worlds_for: None,
            mods: Vec::new(),
            mods_for: None,
            explore_open: false,
            explore: ExploreState::default(),
            tx,
            rx,
        };

        // Find Java in the background.
        {
            let tx = app.tx.clone();
            std::thread::spawn(move || {
                let list = java::detect();
                let _ = tx.send(Event::Javas(list));
            });
        }
        if app.manifest_loading {
            app.spawn_manifest_fetch();
        }
        app
    }

    // ---------- events ----------

    fn handle_events(&mut self) {
        let mut events = Vec::new();
        while let Ok(ev) = self.rx.try_recv() {
            events.push(ev);
        }
        for ev in events {
            match ev {
                Event::InstallProgress { key, status, frac } => {
                    if let Some(st) = self.installs.get_mut(&key) {
                        st.status = status;
                        st.frac = frac;
                    }
                }
                Event::InstallDone { key, result } => match result {
                    Ok(()) => {
                        self.installs.remove(&key);
                        self.status = "Install complete.".to_string();
                        if let Some(inst) = self.instances.iter_mut().find(|i| i.key == key) {
                            if let Some(fresh) = Instance::load(&inst.dir) {
                                *inst = fresh;
                            }
                        }
                        instances::sort_instances(&mut self.instances);
                        if self.mods_for.as_deref() == Some(key.as_str()) {
                            self.mods_for = None;
                        }
                        self.push_log(&key, "Version files are installed.".to_string(), Some(ui::GREEN));
                    }
                    Err(e) => {
                        if let Some(st) = self.installs.get_mut(&key) {
                            st.error = Some(e.clone());
                            st.status = "Install failed".to_string();
                        }
                        self.status = format!("Install failed: {e}");
                        self.push_log(&key, format!("Install failed: {e}"), Some(ui::RED));
                    }
                },
                Event::Log { key, line } => {
                    if let Some(f) = self.log_files.get_mut(&key) {
                        let _ = writeln!(f, "{line}");
                    }
                    self.push_log(&key, line, None);
                }
                Event::Exited { key, code } => {
                    self.running.remove(&key);
                    self.log_files.remove(&key);
                    let started = self.launched_at.remove(&key);
                    let (line, color) = match code {
                        Some(0) => ("Game exited.".to_string(), Some(ui::GREEN)),
                        Some(c) => (format!("Game exited with code {c}."), Some(ui::RED)),
                        None => ("Game stopped.".to_string(), Some(ui::RED)),
                    };
                    self.status = line.clone();
                    self.push_log(&key, line, color);
                    if !matches!(code, Some(0)) {
                        if let (Some(started), Some(inst)) = (
                            started,
                            self.instances.iter().find(|i| i.key == key).cloned(),
                        ) {
                            if let Some(path) = newest_crash_log(&inst, started) {
                                let text = fs::read_to_string(&path).unwrap_or_else(|e| {
                                    format!("Cannot read the crash report: {e}")
                                });
                                let title = path
                                    .file_name()
                                    .map(|s| s.to_string_lossy().to_string())
                                    .unwrap_or_else(|| "Crash report".to_string());
                                let dir = path
                                    .parent()
                                    .map(|p| p.to_path_buf())
                                    .unwrap_or_else(|| inst.minecraft_dir());
                                self.push_log(
                                    &key,
                                    format!("Crash report: {}", path.display()),
                                    Some(ui::RED),
                                );
                                self.dialog = Dialog::CrashReport {
                                    key: key.clone(),
                                    title,
                                    dir,
                                    text,
                                };
                            }
                        }
                    }
                }
                Event::Manifest(res) => {
                    self.manifest_loading = false;
                    match res {
                        Ok(m) => {
                            self.manifest = Some(m);
                            self.status = "Version list updated.".to_string();
                        }
                        Err(e) => {
                            self.status = format!("Version list error: {e}");
                        }
                    }
                }
                Event::Javas(list) => {
                    self.javas = list;
                    self.javas_loaded = true;
                }
                Event::ModSearch { seq, result } => {
                    if seq == self.explore.seq {
                        self.explore.loading = false;
                        self.explore.searched = true;
                        match result {
                            Ok(r) => {
                                self.status = format!(
                                    "Found {} results on {}.",
                                    r.total_hits,
                                    self.explore.source.label()
                                );
                                self.explore.results = r.hits;
                                self.explore.total = r.total_hits;
                                self.explore.error = None;
                            }
                            Err(e) => {
                                self.explore.results.clear();
                                self.explore.total = 0;
                                self.explore.error = Some(e.clone());
                                self.status = format!(
                                    "{} search failed: {e}",
                                    self.explore.source.label()
                                );
                            }
                        }
                    }
                }
                Event::ModVersions { project_id, result } => {
                    if let Some(p) = self.explore.open.as_mut() {
                        if p.hit.project_id == project_id {
                            p.loading = false;
                            match result {
                                Ok(v) => {
                                    p.versions = v;
                                    p.error = None;
                                }
                                Err(e) => {
                                    p.versions.clear();
                                    p.error = Some(e.clone());
                                    self.status = format!("Could not load mod versions: {e}");
                                }
                            }
                        }
                    }
                }
                Event::ModProgress {
                    project_id,
                    status,
                    frac,
                } => {
                    if let Some((p, _)) = &self.explore.installing {
                        if p == &project_id {
                            self.explore.install_status = status;
                            self.explore.install_frac = frac;
                        }
                    }
                }
                Event::ModIcon { url, result } => {
                    self.icon_reqs.remove(&url);
                    match result {
                        Ok(bytes) => match image::load_from_memory(&bytes) {
                            Ok(img) => {
                                let rgba = img.to_rgba8();
                                let size = [rgba.width() as usize, rgba.height() as usize];
                                let color = egui::ColorImage::from_rgba_unmultiplied(size, &rgba);
                                let tex = self.ctx.load_texture(
                                    format!("mod-icon-{url}"),
                                    color,
                                    egui::TextureOptions::LINEAR,
                                );
                                self.icons.insert(url, tex);
                            }
                            Err(_) => {
                                self.icon_failed.insert(url);
                            }
                        },
                        Err(_) => {
                            self.icon_failed.insert(url);
                        }
                    }
                }
                Event::PackReady {
                    project_id,
                    path,
                    result,
                } => {
                    if let Some((p, _)) = &self.explore.installing {
                        if p == &project_id {
                            self.explore.installing = None;
                        }
                    }
                    self.explore.install_frac = 0.0;
                    self.explore.install_status.clear();
                    self.explore.install_title.clear();
                    match result {
                        Ok(()) => {
                            self.status = "Modpack downloaded. Review the install dialog.".to_string();
                            self.open_modpack_for_path(path);
                        }
                        Err(e) => {
                            self.status = format!("Modpack download failed: {e}");
                        }
                    }
                }
                Event::ModInstall { project_id, key, result } => {
                    if self.mods_for.as_deref() == Some(key.as_str()) {
                        self.mods_for = None;
                    }
                    if let Some((p, _)) = &self.explore.installing {
                        if p == &project_id {
                            self.explore.installing = None;
                        }
                    }
                    self.explore.install_frac = 0.0;
                    self.explore.install_status.clear();
                    self.explore.install_title.clear();
                    match result {
                        Ok((title, files)) => {
                            let list = files.join(", ");
                            let folder = match self.explore.mode {
                                ExploreKind::ResourcePack => "resourcepacks folder",
                                ExploreKind::ShaderPack => "shaderpacks folder",
                                _ => "mods folder",
                            };
                            self.status = format!("Installed {title} to the {folder}.");
                            self.push_log(
                                &key,
                                format!("[Explore] Installed {title}: {list}"),
                                Some(ui::GREEN),
                            );
                        }
                        Err(e) => {
                            self.status = format!("Install failed: {e}");
                            self.push_log(
                                &key,
                                format!("[Explore] Install failed: {e}"),
                                Some(ui::RED),
                            );
                        }
                    }
                }
            }
        }
    }

    pub fn push_log(&mut self, key: &str, text: String, color: Option<Color32>) {
        let dq = self.logs.entry(key.to_string()).or_default();
        dq.push_back(LogLine { text, color });
        while dq.len() > 3000 {
            dq.pop_front();
        }
    }

    fn ensure_log_loaded(&mut self, key: &str) {
        if self.logs.contains_key(key) {
            return;
        }
        let mut dq: VecDeque<LogLine> = VecDeque::new();
        if let Ok(text) = fs::read_to_string(self.dirs.logs.join(format!("{key}.log"))) {
            let lines: Vec<&str> = text.lines().collect();
            let start = lines.len().saturating_sub(800);
            for l in &lines[start..] {
                dq.push_back(LogLine {
                    text: l.to_string(),
                    color: None,
                });
            }
        }
        self.logs.insert(key.to_string(), dq);
    }

    // ---------- helpers ----------

    pub fn selected_instance(&self) -> Option<&Instance> {
        let k = self.selected.as_ref()?;
        self.instances.iter().find(|i| &i.key == k)
    }

    pub fn effective_java_path(&self, inst: &Instance) -> String {
        if !inst.java_path.is_empty() {
            return inst.java_path.clone();
        }
        if !self.settings.java_path.is_empty() {
            return self.settings.java_path.clone();
        }
        self.javas.first().map(|j| j.path.clone()).unwrap_or_default()
    }

    pub fn java_summary(&self) -> String {
        if !self.javas_loaded {
            return "Looking for Java...".to_string();
        }
        let path = match self.selected_instance() {
            Some(i) => self.effective_java_path(i),
            None => {
                if !self.settings.java_path.is_empty() {
                    self.settings.java_path.clone()
                } else {
                    self.javas.first().map(|j| j.path.clone()).unwrap_or_default()
                }
            }
        };
        if path.is_empty() {
            return "No Java found. Set it in Settings.".to_string();
        }
        match self.javas.iter().find(|j| j.path == path) {
            Some(j) => format!("Java {}", j.version),
            None => format!("Java: {path}"),
        }
    }

    pub fn spawn_manifest_fetch(&mut self) {
        self.manifest_loading = true;
        let tx = self.tx.clone();
        let cache = self.dirs.manifest_cache();
        std::thread::spawn(move || {
            let res = (|| -> Result<VersionManifest, String> {
                let client = http::client()?;
                let (m, text) = mojang::fetch_manifest(&client)?;
                if let Some(p) = cache.parent() {
                    let _ = fs::create_dir_all(p);
                }
                let _ = fs::write(&cache, text);
                Ok(m)
            })();
            let _ = tx.send(Event::Manifest(res));
        });
    }

    // ---------- dialogs ----------

    pub fn open_create_dialog(&mut self) {
        let version = self
            .manifest
            .as_ref()
            .map(|m| m.latest.release.clone())
            .unwrap_or_default();
        self.dialog = Dialog::Create(CreateDialog {
            name: "New Instance".to_string(),
            group: String::new(),
            icon: "default".to_string(),
            query: String::new(),
            version,
            loader: LoaderKind::Vanilla,
            version_tab: VersionTab::Release,
        });
        if self.manifest.is_none() && !self.manifest_loading {
            self.spawn_manifest_fetch();
        }
    }

    pub fn open_settings_dialog(&mut self) {
        self.dialog = Dialog::GlobalSettings(self.settings.clone());
    }

    pub fn open_accounts_dialog(&mut self) {
        self.dialog = Dialog::Accounts {
            input: String::new(),
            editing: None,
            error: None,
        };
    }

    pub fn open_instance_settings(&mut self, key: &str) {
        let Some(inst) = self.instances.iter().find(|i| i.key == key).cloned() else {
            return;
        };
        self.dialog = Dialog::InstanceSettings(InstanceSettingsDialog {
            key: key.to_string(),
            mc_version: inst.mc_version.clone(),
            loader: inst.loader(),
            apply_version: false,
            edit: inst,
            tab: 0,
        });
    }

    // ---------- actions ----------

    pub fn select_instance(&mut self, key: &str) {
        self.explore_open = false;
        if self.selected.as_deref() != Some(key) {
            self.selected = Some(key.to_string());
            self.worlds_for = None;
            self.mods_for = None;
            self.ensure_log_loaded(key);
            if self.tab == 1 {
                self.load_worlds();
            } else if self.tab == 2 {
                self.load_mods();
            }
        }
        self.push_recent(key);
    }

    /// Go back to the Instances overview page.
    pub fn go_instances(&mut self) {
        self.explore_open = false;
        self.selected = None;
        self.tab = 0;
        self.worlds_for = None;
        self.mods_for = None;
    }

    // ---------- mod explorer (Modrinth) ----------

    /// Instance for the current Explore tab: the chosen target, the selected
    /// instance, or the first usable instance. Mods need a modded instance.
    pub fn explore_target_instance(&self) -> Option<&Instance> {
        let needs_mods = self.explore.mode == ExploreKind::Mod;
        let ok = |i: &Instance| {
            if needs_mods {
                i.is_modded()
            } else {
                !i.mc_version.is_empty()
            }
        };
        if let Some(k) = &self.explore.target {
            if let Some(i) = self.instances.iter().find(|i| &i.key == k && ok(i)) {
                return Some(i);
            }
        }
        if let Some(k) = &self.selected {
            if let Some(i) = self.instances.iter().find(|i| &i.key == k && ok(i)) {
                return Some(i);
            }
        }
        self.instances.iter().find(|i| ok(i))
    }

    pub fn go_explore(&mut self) {
        self.explore_open = true;
        self.selected = None;
        self.tab = 0;
        self.worlds_for = None;
        self.mods_for = None;
        if !self.explore.loading && !self.explore.searched {
            self.explore_search();
        }
        self.explore_refresh_project();
    }

    pub fn explore_search(&mut self) {
        self.explore.searched = false;
        let kind = self.explore.mode;
        let source = self.explore.source;
        let query = self.explore.query.clone();
        let needs_target = kind != ExploreKind::Modpack;
        let inst = if needs_target {
            self.explore_target_instance().cloned()
        } else {
            None
        };
        let target_bad = needs_target
            && match &inst {
                None => true,
                Some(i) => kind == ExploreKind::Mod && !i.is_modded(),
            };
        if target_bad {
            self.explore.loading = false;
            self.explore.results.clear();
            self.explore.total = 0;
            self.explore.error = None;
            self.explore.searched = true;
            return;
        }
        self.explore.seq += 1;
        let seq = self.explore.seq;
        self.explore.loading = true;
        self.explore.error = None;
        self.status = format!("Searching {}...", source.label());
        let tx = self.tx.clone();
        std::thread::spawn(move || {
            let res = (|| -> Result<modrinth::SearchResponse, String> {
                let client = http::client()?;
                let mc = match kind {
                    ExploreKind::Modpack => "",
                    _ => inst.as_ref().map(|i| i.mc_version.as_str()).unwrap_or(""),
                };
                match source {
                    ExploreSource::Modrinth => {
                        let kind_str = match kind {
                            ExploreKind::Mod => "mod",
                            ExploreKind::Modpack => "modpack",
                            ExploreKind::ResourcePack => "resourcepack",
                            ExploreKind::ShaderPack => "shader",
                        };
                        let loaders: Vec<&str> = if kind == ExploreKind::Mod {
                            inst.as_ref().map(modrinth::loaders_for).unwrap_or_default()
                        } else {
                            Vec::new()
                        };
                        modrinth::search(&client, &query, kind_str, &loaders, mc, 30)
                    }
                    ExploreSource::CurseForge => {
                        let class_id = match kind {
                            ExploreKind::Mod => curseforge::CLASS_MOD,
                            ExploreKind::Modpack => curseforge::CLASS_MODPACK,
                            ExploreKind::ResourcePack => curseforge::CLASS_RESOURCEPACK,
                            ExploreKind::ShaderPack => curseforge::CLASS_SHADER,
                        };
                        let loader = if kind == ExploreKind::Mod {
                            inst.as_ref().and_then(curseforge::loader_type)
                        } else {
                            None
                        };
                        curseforge::search(&client, &query, class_id, mc, loader, 30)
                    }
                }
            })();
            let _ = tx.send(Event::ModSearch { seq, result: res });
        });
    }

    pub fn explore_open_project(&mut self, hit: modrinth::SearchHit) {
        let kind = self.explore.mode;
        let source = self.explore.source;
        let project_id = hit.project_id.clone();
        let inst = if kind == ExploreKind::Modpack {
            None
        } else {
            match self.explore_target_instance().cloned() {
                Some(i) => Some(i),
                None => return,
            }
        };
        let mc = inst
            .as_ref()
            .map(|i| i.mc_version.clone())
            .unwrap_or_default();
        let open_loader = match kind {
            ExploreKind::Modpack => "modpack".to_string(),
            ExploreKind::ResourcePack => "resourcepack".to_string(),
            ExploreKind::ShaderPack => "shader".to_string(),
            ExploreKind::Mod => match inst.as_ref().and_then(modrinth::loader_for) {
                Some(l) => l.to_string(),
                None => return,
            },
        };
        let cf_loader = inst
            .as_ref()
            .and_then(curseforge::loader_label)
            .unwrap_or("");
        self.explore.open = Some(OpenProject {
            hit,
            loader: open_loader,
            mc: mc.clone(),
            versions: Vec::new(),
            loading: true,
            error: None,
        });
        let tx = self.tx.clone();
        std::thread::spawn(move || {
            let res = (|| -> Result<Vec<modrinth::ModVersion>, String> {
                let client = http::client()?;
                match source {
                    ExploreSource::Modrinth => match kind {
                        ExploreKind::Mod => {
                            let i = inst.as_ref().ok_or("No target instance.")?;
                            let loaders = modrinth::version_loaders(i);
                            modrinth::versions_for(&client, &project_id, &loaders, &mc, i.is_quilt())
                        }
                        ExploreKind::Modpack => modrinth::fetch_versions(&client, &project_id, &[], ""),
                        _ => modrinth::fetch_versions(&client, &project_id, &[], &mc),
                    },
                    ExploreSource::CurseForge => {
                        let loader = if cf_loader.is_empty() {
                            None
                        } else {
                            Some(cf_loader)
                        };
                        match kind {
                            ExploreKind::Modpack => {
                                curseforge::fetch_versions(&client, &project_id, "", None)
                            }
                            ExploreKind::Mod => {
                                curseforge::fetch_versions(&client, &project_id, &mc, loader)
                            }
                            _ => curseforge::fetch_versions(&client, &project_id, &mc, None),
                        }
                    }
                }
            })();
            let _ = tx.send(Event::ModVersions {
                project_id,
                result: res,
            });
        });
    }

    /// Download the modpack file of a version, then open the install dialog.
    pub fn download_modpack(&mut self, project_id: &str, title: &str, version: modrinth::ModVersion) {
        if self.explore.installing.is_some() {
            self.status = "Wait for the current download to finish.".to_string();
            return;
        }
        let source = self.explore.source;
        let file = version
            .files
            .iter()
            .find(|f| f.primary)
            .or_else(|| version.files.first())
            .cloned();
        let Some(file) = file else {
            self.status = "This modpack version has no files.".to_string();
            return;
        };
        if source == ExploreSource::Modrinth && file.url.is_empty() {
            self.status = "This modpack version has no files.".to_string();
            return;
        }
        let safe: String = file
            .filename
            .chars()
            .map(|c| match c {
                '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|' => '_',
                _ => c,
            })
            .collect();
        let dest = self.dirs.meta.join("modpacks").join(safe);
        let project_id = project_id.to_string();
        let title = title.to_string();
        self.explore.installing = Some((project_id.clone(), version.id.clone()));
        self.explore.install_title = title.clone();
        self.explore.install_status = "Starting download".to_string();
        self.explore.install_frac = 0.0;
        self.status = format!("Downloading modpack {title}...");
        let url = file.url.clone();
        let file_id = version.id.clone();
        let sha1 = file.hashes.get("sha1").cloned();
        let tx = self.tx.clone();
        std::thread::spawn(move || {
            let res = (|| -> Result<(), String> {
                let client = http::client()?;
                if let Some(p) = dest.parent() {
                    let _ = fs::create_dir_all(p);
                }
                let url = if url.is_empty() {
                    curseforge::resolve_download_url(&client, &project_id, &file_id)?
                } else {
                    url
                };
                http::download_one_progress(
                    &client,
                    &http::Job {
                        url,
                        dest: dest.clone(),
                        sha1,
                    },
                    &mut |done, tot| {
                        let f = match tot {
                            Some(t) if t > 0 => done as f32 / t as f32,
                            _ => 0.0,
                        };
                        let _ = tx.send(Event::ModProgress {
                            project_id: project_id.clone(),
                            status: "Downloading modpack".to_string(),
                            frac: f.clamp(0.0, 1.0),
                        });
                    },
                )?;
                Ok(())
            })();
            let _ = tx.send(Event::PackReady {
                project_id,
                path: dest,
                result: res,
            });
        });
    }

    /// Reload the open project version list, for example after the target changed.
    pub fn explore_refresh_project(&mut self) {
        let Some(open) = self.explore.open.take() else {
            return;
        };
        self.explore_open_project(open.hit);
    }

    pub fn explore_close_project(&mut self) {
        self.explore.open = None;
    }

    /// Open the file picker dialog for a mod version.
    pub fn open_mod_file_dialog(
        &mut self,
        project_id: &str,
        title: &str,
        version: modrinth::ModVersion,
    ) {
        if self.explore.installing.is_some() {
            self.status = "Wait for the current mod download to finish.".to_string();
            return;
        }
        let file_idx = version.files.iter().position(|f| f.primary).unwrap_or(0);
        let ext = match self.explore.mode {
            ExploreKind::ResourcePack | ExploreKind::ShaderPack => "zip",
            _ => "jar",
        };
        let filename = version
            .files
            .get(file_idx)
            .map(|f| f.filename.clone())
            .filter(|n| !n.is_empty())
            .unwrap_or_else(|| format!("{}.{}", version.version_number, ext));
        self.dialog = Dialog::ModFile(ModFileDialog {
            kind: self.explore.mode,
            source: self.explore.source,
            project_id: project_id.to_string(),
            title: title.to_string(),
            version,
            file_idx,
            filename,
            focused_once: false,
        });
    }

    /// Start the selected file download. The file name comes from the dialog.
    pub fn install_mod_file(&mut self, d: &ModFileDialog) {
        if self.explore.installing.is_some() {
            self.status = "Wait for the current mod download to finish.".to_string();
            return;
        }
        let Some(inst) = self.explore_target_instance().cloned() else {
            self.status = "No instance to install into. Create one first.".to_string();
            return;
        };
        let key = inst.key.clone();
        let mods_dir = modrinth::mods_dir(&inst);
        let loaders = modrinth::version_loaders(&inst);
        let quilt = inst.is_quilt();
        let cf_loader = curseforge::loader_label(&inst);
        let mc = inst.mc_version.clone();
        let dest_dir = match d.kind {
            ExploreKind::ResourcePack => inst.minecraft_dir().join("resourcepacks"),
            ExploreKind::ShaderPack => inst.minecraft_dir().join("shaderpacks"),
            _ => mods_dir.clone(),
        };
        let kind = d.kind;
        let source = d.source;
        let project_id = d.project_id.clone();
        let title = d.title.clone();
        self.explore.installing = Some((project_id.clone(), d.version.id.clone()));
        self.explore.install_title = title.clone();
        self.explore.install_status = "Starting download".to_string();
        self.explore.install_frac = 0.0;
        self.status = format!("Installing {title}...");
        self.dialog = Dialog::None;
        let version = d.version.clone();
        let choice = Some((d.file_idx, d.filename.clone()));
        let tx = self.tx.clone();
        std::thread::spawn(move || {
            let res = (|| -> Result<(String, Vec<String>), String> {
                let client = http::client()?;
                let mut progress = |status: &str, frac: f32| {
                    let _ = tx.send(Event::ModProgress {
                        project_id: project_id.clone(),
                        status: status.to_string(),
                        frac,
                    });
                };
                let files = match (kind, source) {
                    (ExploreKind::Mod, ExploreSource::Modrinth) => modrinth::install_version_progress(
                        &client,
                        &version,
                        &mods_dir,
                        &loaders,
                        &mc,
                        quilt,
                        choice,
                        &mut progress,
                    )?,
                    (ExploreKind::Mod, ExploreSource::CurseForge) => curseforge::install_mod_progress(
                        &client,
                        &version,
                        choice,
                        &mods_dir,
                        &mc,
                        cf_loader,
                        &mut progress,
                    )?,
                    (_, ExploreSource::Modrinth) => modrinth::install_file_only_progress(
                        &client,
                        &version,
                        &dest_dir,
                        choice,
                        &mut progress,
                    )?,
                    (_, ExploreSource::CurseForge) => curseforge::download_version_file_progress(
                        &client,
                        &version,
                        choice,
                        &dest_dir,
                        &mut progress,
                    )?,
                };
                Ok((title, files))
            })();
            let _ = tx.send(Event::ModInstall {
                project_id,
                key,
                result: res,
            });
        });
    }

    /// Load a mod icon from memory or disk, or start a background download.
    pub fn ensure_mod_icon(&mut self, url: &str) -> Option<egui::TextureHandle> {
        if url.is_empty() {
            return None;
        }
        if let Some(t) = self.icons.get(url) {
            return Some(t.clone());
        }
        if self.icon_failed.contains(url) || self.icon_reqs.contains(url) {
            return None;
        }
        let cache = self
            .dirs
            .meta
            .join("mod-icons")
            .join(format!("{}.img", http::sha1_hex(url.as_bytes())));
        if let Ok(bytes) = fs::read(&cache) {
            if let Ok(img) = image::load_from_memory(&bytes) {
                let rgba = img.to_rgba8();
                let color =
                    egui::ColorImage::from_rgba_unmultiplied([rgba.width() as usize, rgba.height() as usize], &rgba);
                let tex = self
                    .ctx
                    .load_texture(format!("mod-icon-{url}"), color, egui::TextureOptions::LINEAR);
                self.icons.insert(url.to_string(), tex.clone());
                return Some(tex);
            }
        }
        self.icon_reqs.insert(url.to_string());
        let tx = self.tx.clone();
        let url = url.to_string();
        std::thread::spawn(move || {
            let result = (|| -> Result<Vec<u8>, String> {
                let client = http::client()?;
                let bytes = modrinth::fetch_bytes(&client, &url)?;
                if let Some(p) = cache.parent() {
                    let _ = fs::create_dir_all(p);
                }
                let _ = fs::write(&cache, &bytes);
                Ok(bytes)
            })();
            let _ = tx.send(Event::ModIcon { url, result });
        });
        None
    }

    pub fn push_recent(&mut self, key: &str) {
        self.recent.retain(|k| k != key);
        self.recent.insert(0, key.to_string());
        self.recent.truncate(3);
    }

    pub fn apply_action(&mut self, action: Action) {
        match action {
            Action::Select(k) => self.select_instance(&k),
            Action::Launch(k) => {
                self.select_instance(&k);
                self.start_launch(k);
            }
            Action::Kill(k) => self.kill_instance(&k),
            Action::OpenFolder(k) => {
                if let Some(inst) = self.instances.iter().find(|i| i.key == k) {
                    open_path(&inst.minecraft_dir());
                }
            }
            Action::Settings(k) => self.open_instance_settings(&k),
            Action::Copy(k) => self.copy_instance(&k),
            Action::Delete(k) => self.dialog = Dialog::Delete { key: k },
        }
    }

    pub fn create_from_dialog(&mut self, d: &CreateDialog) {
        let name = d.name.trim();
        if name.is_empty() {
            self.status = "Enter an instance name.".to_string();
            return;
        }
        if d.version.is_empty() {
            self.status = "Select a Minecraft version.".to_string();
            return;
        }
        match instances::create_instance(&self.dirs.instances, name, d.group.trim(), &d.icon) {
            Ok(inst) => {
                let key = inst.key.clone();
                let mc = d.version.clone();
                let loader = d.loader;
                self.instances.push(inst);
                instances::sort_instances(&mut self.instances);
                self.explore_open = false;
                self.selected = Some(key.clone());
                self.push_recent(&key);
                self.ensure_log_loaded(&key);
                self.tab = 0;
                self.worlds_for = None;
                self.dialog = Dialog::None;
                self.status = format!("Creating instance {name}...");
                self.start_install(key, mc, loader, None);
            }
            Err(e) => {
                self.status = format!("Cannot create instance: {e}");
            }
        }
    }

    pub fn start_install(
        &mut self,
        key: String,
        mc: String,
        loader: LoaderKind,
        loader_version: Option<String>,
    ) {
        self.begin_install(&key);
        let dirs = self.dirs.clone();
        let tx = self.tx.clone();
        let key2 = key.clone();
        let inst_dir = match self.instances.iter().find(|i| i.key == key) {
            Some(i) => i.dir.clone(),
            None => self.dirs.instances.join(&key),
        };
        let java_path = match self.instances.iter().find(|i| i.key == key) {
            Some(i) => self.effective_java_path(i),
            None => self.default_java_path(),
        };
        std::thread::spawn(move || {
            let res = (|| -> Result<(), String> {
                let client = http::client()?;
                let mut loader_version = loader_version.unwrap_or_default();
                if loader_version.is_empty() {
                    match loader {
                        LoaderKind::Vanilla => {}
                        LoaderKind::Fabric => {
                            mojang::progress(&tx, &key2, "Fetching Fabric loader list", 0.005);
                            loader_version = fabric::fetch_loader_version(&client, &mc)?;
                        }
                        LoaderKind::Quilt => {
                            mojang::progress(&tx, &key2, "Fetching Quilt loader list", 0.005);
                            loader_version = quilt::fetch_loader_version(&client, &mc)?;
                        }
                        LoaderKind::NeoForge => {
                            mojang::progress(&tx, &key2, "Finding NeoForge version", 0.005);
                            loader_version = neoforge::fetch_latest(&client, &mc)?;
                        }
                    }
                }
                install_version_files(
                    &dirs,
                    &client,
                    &inst_dir,
                    &mc,
                    loader,
                    &loader_version,
                    &java_path,
                    &tx,
                    &key2,
                    0.0,
                    1.0,
                )
            })();
            let _ = tx.send(Event::InstallDone { key: key2, result: res });
        });
    }

    fn begin_install(&mut self, key: &str) {
        self.installs.insert(
            key.to_string(),
            InstallState {
                status: "Preparing...".to_string(),
                frac: 0.0,
                error: None,
            },
        );
        self.tab = 0;
    }

    fn default_java_path(&self) -> String {
        if !self.settings.java_path.is_empty() {
            self.settings.java_path.clone()
        } else {
            self.javas.first().map(|j| j.path.clone()).unwrap_or_default()
        }
    }

    // ---------- Modrinth modpacks (.mrpack) ----------

    /// Let the user pick a `.mrpack` file and show the install dialog.
    pub fn open_modpack_picker(&mut self) {
        let picked = rfd::FileDialog::new()
            .add_filter("Modrinth modpack", &["mrpack"])
            .pick_file();
        if let Some(path) = picked {
            self.open_modpack_for_path(path);
        }
    }

    /// Read a Modrinth `.mrpack` or CurseForge modpack zip and show the install dialog.
    pub fn open_modpack_for_path(&mut self, path: PathBuf) {
        let info = if let Ok(index) = modpack::read_index(&path) {
            let deps = &index.dependencies;
            let (loader, loader_version) = if let Some(v) = deps.get("quilt-loader") {
                (LoaderKind::Quilt, v.clone())
            } else if let Some(v) = deps.get("fabric-loader") {
                (LoaderKind::Fabric, v.clone())
            } else if let Some(v) = deps.get("neoforge") {
                (LoaderKind::NeoForge, v.clone())
            } else if deps.contains_key("forge") {
                self.status =
                    "Forge modpacks are not supported yet. Use Fabric, Quilt or NeoForge packs."
                        .to_string();
                return;
            } else {
                (LoaderKind::Vanilla, String::new())
            };
            let mc_version = deps.get("minecraft").cloned().unwrap_or_default();
            let name = if index.name.trim().is_empty() {
                path.file_stem()
                    .map(|s| s.to_string_lossy().to_string())
                    .unwrap_or_else(|| "Modpack".to_string())
            } else {
                index.name.trim().to_string()
            };
            ModpackDialog {
                kind: PackKind::Modrinth,
                path: path.clone(),
                name,
                mc_version,
                loader,
                loader_version,
                files: index.files.len(),
                overrides: "overrides".to_string(),
            }
        } else {
            match curseforge::read_pack_manifest(&path) {
                Ok(info) => ModpackDialog {
                    kind: PackKind::CurseForge,
                    path: path.clone(),
                    name: info.name,
                    mc_version: info.mc_version,
                    loader: info.loader,
                    loader_version: info.loader_version,
                    files: info.files,
                    overrides: info.overrides,
                },
                Err(e) => {
                    self.status = e;
                    return;
                }
            }
        };
        self.dialog = Dialog::Modpack(info);
    }

    /// Create the instance for a modpack and start the install task.
    pub fn start_modpack_install(&mut self, d: &ModpackDialog) {
        let name = d.name.trim();
        if name.is_empty() {
            self.status = "Enter an instance name.".to_string();
            return;
        }
        if d.mc_version.is_empty() {
            self.status = "The modpack has no Minecraft version.".to_string();
            return;
        }
        match instances::create_instance(&self.dirs.instances, name, "", "default") {
            Ok(inst) => {
                let key = inst.key.clone();
                let inst_dir = inst.dir.clone();
                let java_path = self.effective_java_path(&inst);
                self.instances.push(inst);
                instances::sort_instances(&mut self.instances);
                self.explore_open = false;
                self.selected = Some(key.clone());
                self.push_recent(&key);
                self.ensure_log_loaded(&key);
                self.worlds_for = None;
                self.mods_for = None;
                self.dialog = Dialog::None;
                self.begin_install(&key);
                self.status = format!("Installing modpack {name}...");
                let dirs = self.dirs.clone();
                let tx = self.tx.clone();
                let key2 = key.clone();
                let archive = d.path.clone();
                let pack_kind = d.kind;
                let overrides = d.overrides.clone();
                let mc = d.mc_version.clone();
                let loader = d.loader;
                let loader_version = d.loader_version.clone();
                std::thread::spawn(move || {
                    let res = (|| -> Result<(), String> {
                        let client = http::client()?;
                        mojang::progress(&tx, &key2, "Installing modpack loader", 0.01);
                        install_version_files(
                            &dirs,
                            &client,
                            &inst_dir,
                            &mc,
                            loader,
                            &loader_version,
                            &java_path,
                            &tx,
                            &key2,
                            0.0,
                            0.55,
                        )?;
                        let game_dir = inst_dir.join(".minecraft");
                        if pack_kind == PackKind::CurseForge {
                            mojang::progress(&tx, &key2, "Reading modpack manifest", 0.55);
                            let index = curseforge::pack_index(&client, &archive)?;
                            modpack::install_files(
                                &client, &index, &game_dir, &tx, &key2, 0.55, 0.37,
                            )?;
                            mojang::progress(&tx, &key2, "Extracting modpack overrides", 0.93);
                            let mut prefix = overrides.trim().to_string();
                            if !prefix.ends_with('/') {
                                prefix.push('/');
                            }
                            modpack::extract_overrides_from(
                                &archive,
                                &game_dir,
                                &[prefix],
                                &tx,
                                &key2,
                                0.93,
                                0.06,
                            )?;
                        } else {
                            let index = modpack::read_index(&archive)?;
                            modpack::install_files(
                                &client, &index, &game_dir, &tx, &key2, 0.55, 0.37,
                            )?;
                            mojang::progress(&tx, &key2, "Extracting modpack overrides", 0.93);
                            modpack::extract_overrides(
                                &archive, &game_dir, &tx, &key2, 0.93, 0.06,
                            )?;
                        }
                        mojang::progress(&tx, &key2, "Modpack installed", 1.0);
                        Ok(())
                    })();
                    let _ = tx.send(Event::InstallDone { key: key2, result: res });
                });
            }
            Err(e) => {
                self.status = format!("Cannot create instance: {e}");
            }
        }
    }

    pub fn can_launch(&self, inst: &Instance) -> bool {
        !self.running.contains_key(&inst.key)
            && !self
                .installs
                .get(&inst.key)
                .map(|s| s.active())
                .unwrap_or(false)
            && !inst.mc_version.is_empty()
            && self.accounts.active_account().is_some()
    }

    pub fn start_launch(&mut self, key: String) {
        let Some(inst) = self.instances.iter().find(|i| i.key == key).cloned() else {
            return;
        };
        if self.running.contains_key(&key) {
            return;
        }
        self.push_recent(&key);
        if let Some(st) = self.installs.get(&key) {
            if st.active() {
                self.status = "The instance is still installing.".to_string();
                return;
            }
            let err = st.error.clone();
            self.installs.remove(&key);
            if let Some(e) = err {
                self.status = format!("Last install failed: {e}");
            }
        }
        let Some(acc) = self.accounts.active_account().cloned() else {
            self.status = "Add an offline account first.".to_string();
            self.open_accounts_dialog();
            return;
        };
        let java_path = self.effective_java_path(&inst);
        if java_path.is_empty() || !launch::java_matches(&java_path) {
            self.status = "No Java found. Set the Java path in Settings.".to_string();
            self.push_log(
                &key,
                "Launch failed: no Java found. Set the Java path in Settings.".to_string(),
                Some(ui::RED),
            );
            return;
        }
        let major = self.javas.iter().find(|j| j.path == java_path).map(|j| j.major);
        if let Ok(res) = mojang::resolve_version(&self.dirs, &inst.profile_id()) {
            if let (Some(need), Some(got)) = (res.java_major, major) {
                if got < need {
                    self.push_log(
                        &key,
                        format!("Warning: this version needs Java {need} or newer, but Java {got} is selected."),
                        Some(ui::YELLOW),
                    );
                }
            }
        }
        self.ensure_log_loaded(&key);

        let pid_res = {
            let req = LaunchRequest {
                instance: &inst,
                username: &acc.username,
                settings: &self.settings,
                dirs: &self.dirs,
                java_path: &java_path,
                java_major: major,
            };
            launch::launch(&req, self.tx.clone(), key.clone())
        };

        match pid_res {
            Ok(pid) => {
                self.running.insert(key.clone(), pid);
                self.launched_at.insert(key.clone(), SystemTime::now());
                self.status = format!("{} is running (PID {pid})", inst.name);
                self.tab = 0;
                self.logs.insert(key.clone(), VecDeque::new());
                let log_path = self.dirs.logs.join(format!("{key}.log"));
                if let Some(p) = log_path.parent() {
                    let _ = fs::create_dir_all(p);
                }
                match OpenOptions::new()
                    .create(true)
                    .write(true)
                    .truncate(true)
                    .open(&log_path)
                {
                    Ok(f) => {
                        self.log_files.insert(key.clone(), f);
                    }
                    Err(_) => {
                        self.log_files.remove(&key);
                    }
                }
                self.push_log(
                    &key,
                    format!(
                        "Launching {} with Java {} for offline player {} (PID {pid})",
                        inst.name, java_path, acc.username
                    ),
                    Some(ui::GREEN),
                );
            }
            Err(e) => {
                self.status = format!("Launch failed: {e}");
                self.push_log(&key, format!("Launch failed: {e}"), Some(ui::RED));
            }
        }
    }

    pub fn kill_instance(&mut self, key: &str) {
        if let Some(pid) = self.running.get(key).copied() {
            match launch::kill(pid) {
                Ok(()) => self.status = "Stop signal sent.".to_string(),
                Err(e) => self.status = e,
            }
        }
    }

    pub fn copy_instance(&mut self, key: &str) {
        let Some(src) = self.instances.iter().find(|i| i.key == key).cloned() else {
            return;
        };
        let new_name = format!("{} (copy)", src.name);
        let new_key = instances::unique_key(
            &self.dirs.instances,
            &instances::sanitize_dir_name(&new_name),
            None,
        );
        let new_dir = self.dirs.instances.join(&new_key);
        if let Err(e) = instances::copy_dir_all(&src.dir, &new_dir) {
            self.status = format!("Copy failed: {e}");
            return;
        }
        if let Some(mut inst) = Instance::load(&new_dir) {
            inst.key = new_key.clone();
            inst.dir = new_dir;
            inst.name = new_name;
            if let Err(e) = inst.save() {
                self.status = format!("Copy failed: {e}");
                return;
            }
            self.instances.push(inst);
            instances::sort_instances(&mut self.instances);
            self.explore_open = false;
            self.selected = Some(new_key.clone());
            self.push_recent(&new_key);
            self.ensure_log_loaded(&new_key);
            self.status = format!("Copied instance to {new_key}");
        }
    }

    pub fn delete_instance(&mut self, key: &str) {
        if self.running.contains_key(key) {
            self.status = "Cannot delete a running instance. Stop it first.".to_string();
            return;
        }
        if self.installs.get(key).map(|s| s.active()).unwrap_or(false) {
            self.status = "Cannot delete an instance that is installing.".to_string();
            return;
        }
        if let Some(inst) = self.instances.iter().find(|i| i.key == key) {
            if let Err(e) = fs::remove_dir_all(&inst.dir) {
                self.status = format!("Delete failed: {e}");
                return;
            }
        }
        self.instances.retain(|i| i.key != key);
        self.logs.remove(key);
        self.log_files.remove(key);
        self.launched_at.remove(key);
        self.installs.remove(key);
        self.recent.retain(|k| k != key);
        if self.mods_for.as_deref() == Some(key) {
            self.mods_for = None;
        }
        if self.selected.as_deref() == Some(key) {
            self.selected = None;
            self.worlds_for = None;
            self.tab = 0;
        }
        if let Some(sel) = self.selected.clone() {
            self.ensure_log_loaded(&sel);
        } else {
            self.tab = 0;
        }
        self.status = "Instance deleted.".to_string();
    }

    /// Save the instance settings dialog. Renames the folder when the name changed.
    /// Returns the final instance key.
    pub fn apply_instance_settings(&mut self, edit: &Instance) -> Result<String, String> {
        let Some(idx) = self.instances.iter().position(|i| i.key == edit.key) else {
            return Err("Instance not found.".to_string());
        };
        let old = self.instances[idx].clone();
        let mut new = edit.clone();
        if new.name.trim().is_empty() {
            return Err("The instance needs a name.".to_string());
        }
        let mut final_key = old.key.clone();
        if new.name != old.name {
            let new_key = instances::unique_key(
                &self.dirs.instances,
                &instances::sanitize_dir_name(&new.name),
                Some(&old.key),
            );
            if new_key != old.key {
                if self.running.contains_key(&old.key) {
                    return Err("Cannot rename a running instance.".to_string());
                }
                let new_dir = self.dirs.instances.join(&new_key);
                fs::rename(&old.dir, &new_dir).map_err(|e| format!("Rename failed: {e}"))?;
                new.key = new_key.clone();
                new.dir = new_dir;
                final_key = new_key.clone();
                if let Some(l) = self.logs.remove(&old.key) {
                    self.logs.insert(new_key.clone(), l);
                }
                if let Some(f) = self.log_files.remove(&old.key) {
                    self.log_files.insert(new_key.clone(), f);
                }
                if let Some(p) = self.running.remove(&old.key) {
                    self.running.insert(new_key.clone(), p);
                }
                if let Some(t) = self.launched_at.remove(&old.key) {
                    self.launched_at.insert(new_key.clone(), t);
                }
                if let Some(s) = self.installs.remove(&old.key) {
                    self.installs.insert(new_key.clone(), s);
                }
                if self.selected.as_deref() == Some(old.key.as_str()) {
                    self.selected = Some(new_key.clone());
                }
                if self.worlds_for.as_deref() == Some(old.key.as_str()) {
                    self.worlds_for = None;
                }
                if self.mods_for.as_deref() == Some(old.key.as_str()) {
                    self.mods_for = None;
                }
                for r in self.recent.iter_mut() {
                    if r == &old.key {
                        *r = new_key.clone();
                    }
                }
            }
        }
        new.save()?;
        self.instances[idx] = new;
        instances::sort_instances(&mut self.instances);
        Ok(final_key)
    }

    /// Delete one mod file from an instance.
    pub fn remove_mod(&mut self, key: &str, filename: &str) {
        let Some(inst) = self.instances.iter().find(|i| i.key == key).cloned() else {
            return;
        };
        match modrinth::remove_mod(&modrinth::mods_dir(&inst), filename) {
            Ok(()) => {
                self.mods_for = None;
                if self.selected.as_deref() == Some(key) {
                    self.load_mods();
                }
                self.status = format!("Removed {filename}.");
            }
            Err(e) => {
                self.status = format!("Could not remove mod: {e}");
            }
        }
    }

    pub fn load_mods(&mut self) {
        let Some(key) = self.selected.clone() else {
            return;
        };
        if self.mods_for.as_deref() == Some(key.as_str()) {
            return;
        }
        let list = self
            .instances
            .iter()
            .find(|i| i.key == key)
            .map(|i| modrinth::list_installed(&modrinth::mods_dir(i)))
            .unwrap_or_default();
        self.mods = list;
        self.mods_for = Some(key);
    }

    pub fn load_worlds(&mut self) {
        let Some(key) = self.selected.clone() else {
            return;
        };
        if self.worlds_for.as_deref() == Some(key.as_str()) {
            return;
        }
        let mut list: Vec<WorldEntry> = Vec::new();
        if let Some(inst) = self.instances.iter().find(|i| i.key == key) {
            if let Ok(rd) = fs::read_dir(inst.saves_dir()) {
                for e in rd.flatten() {
                    let p = e.path();
                    if p.is_dir() && p.join("level.dat").is_file() {
                        list.push(WorldEntry {
                            folder: e.file_name().to_string_lossy().to_string(),
                            dir: p,
                        });
                    }
                }
            }
        }
        list.sort_by(|a, b| a.folder.to_lowercase().cmp(&b.folder.to_lowercase()));
        self.worlds = list;
        self.worlds_for = Some(key);
    }
}

impl eframe::App for App {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.handle_events();
        ui::draw(ctx, self);
        let busy = self.manifest_loading
            || !self.javas_loaded
            || !self.icon_reqs.is_empty()
            || self.installs.values().any(|s| s.active())
            || !self.running.is_empty()
            || self.explore.loading
            || self.explore.installing.is_some()
            || self
                .explore
                .open
                .as_ref()
                .map(|p| p.loading)
                .unwrap_or(false);
        if busy {
            ctx.request_repaint_after(Duration::from_millis(80));
        }
    }
}

/// Download the Minecraft version and the chosen mod loader into an instance.
/// `base` and `span` map the progress into a part of a larger task.
fn install_version_files(
    dirs: &Dirs,
    client: &reqwest::blocking::Client,
    inst_dir: &Path,
    mc: &str,
    loader: LoaderKind,
    loader_version: &str,
    java_path: &str,
    tx: &Sender<Event>,
    key: &str,
    base: f32,
    span: f32,
) -> Result<(), String> {
    let mut inst = Instance::load(inst_dir)
        .ok_or_else(|| "The instance settings could not be read.".to_string())?;
    inst.mc_version = mc.to_string();
    match loader {
        LoaderKind::Vanilla => {
            inst.fabric_loader.clear();
            inst.quilt_loader.clear();
            inst.neoforge_version.clear();
        }
        LoaderKind::Fabric => {
            inst.fabric_loader = loader_version.to_string();
            inst.quilt_loader.clear();
            inst.neoforge_version.clear();
        }
        LoaderKind::Quilt => {
            inst.quilt_loader = loader_version.to_string();
            inst.fabric_loader.clear();
            inst.neoforge_version.clear();
        }
        LoaderKind::NeoForge => {
            inst.neoforge_version = loader_version.to_string();
            inst.fabric_loader.clear();
            inst.quilt_loader.clear();
        }
    }
    inst.save()?;
    let game_dir = inst_dir.join(".minecraft");
    let _ = fs::create_dir_all(&game_dir);
    match loader {
        LoaderKind::Vanilla => {
            mojang::install_vanilla(dirs, client, mc, &game_dir, tx, key, base, span)?;
        }
        LoaderKind::Fabric => {
            mojang::install_vanilla(dirs, client, mc, &game_dir, tx, key, base, span * 0.95)?;
            mojang::progress(tx, key, "Installing Fabric profile", base + span * 0.97);
            fabric::install_profile(dirs, client, mc, loader_version, tx, key)?;
            mojang::progress(tx, key, "Download complete", base + span);
        }
        LoaderKind::Quilt => {
            mojang::install_vanilla(dirs, client, mc, &game_dir, tx, key, base, span * 0.95)?;
            mojang::progress(tx, key, "Installing Quilt profile", base + span * 0.97);
            quilt::install_profile(dirs, client, mc, loader_version, tx, key)?;
            mojang::progress(tx, key, "Download complete", base + span);
        }
        LoaderKind::NeoForge => {
            mojang::install_vanilla(dirs, client, mc, &game_dir, tx, key, base, span * 0.68)?;
            neoforge::install(
                dirs,
                java_path,
                loader_version,
                tx,
                key,
                base + span * 0.7,
                span * 0.3,
            )?;
            mojang::progress(tx, key, "Download complete", base + span);
        }
    }
    Ok(())
}

/// Find a crash report or JVM error log that was written after `since`.
/// Looks in `.minecraft/crash-reports` and in the game folder.
fn newest_crash_log(inst: &Instance, since: SystemTime) -> Option<PathBuf> {
    let game_dir = inst.minecraft_dir();
    let dirs = [
        (game_dir.join("crash-reports"), false),
        (game_dir, true),
    ];
    let mut found: Vec<(SystemTime, PathBuf)> = Vec::new();
    for (dir, jvm_only) in &dirs {
        let Ok(rd) = fs::read_dir(dir) else {
            continue;
        };
        for e in rd.flatten() {
            let p = e.path();
            if !p.is_file() {
                continue;
            }
            let name = e.file_name().to_string_lossy().to_lowercase();
            let ok = if *jvm_only {
                name.starts_with("hs_err_pid") && name.ends_with(".log")
            } else {
                name.ends_with(".txt")
            };
            if !ok {
                continue;
            }
            if let Ok(modified) = e.metadata().and_then(|m| m.modified()) {
                if modified + Duration::from_secs(2) >= since {
                    found.push((modified, p));
                }
            }
        }
    }
    found.sort_by(|a, b| b.0.cmp(&a.0));
    found.into_iter().next().map(|(_, p)| p)
}

pub fn open_path(path: &Path) {
    let _ = fs::create_dir_all(path);
    let p = path.to_string_lossy().to_string();
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        let mut cmd = std::process::Command::new("explorer");
        cmd.arg(&p);
        // explorer uses its own process; no console window is opened for it.
        let _ = cmd.creation_flags(0x08000000);
        let _ = cmd.spawn();
    }
    #[cfg(target_os = "macos")]
    {
        let _ = std::process::Command::new("open").arg(&p).spawn();
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        let _ = std::process::Command::new("xdg-open").arg(&p).spawn();
    }
}

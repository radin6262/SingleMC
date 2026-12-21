use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

#[derive(Clone, Debug)]
pub struct DetectedJava {
    pub path: String,
    pub version: String,
    pub major: u32,
}

pub fn java_exe_name() -> &'static str {
    if cfg!(windows) {
        "java.exe"
    } else {
        "java"
    }
}

/// Find Java installations that are on this computer.
pub fn detect() -> Vec<DetectedJava> {
    let mut candidates: Vec<PathBuf> = Vec::new();
    if let Ok(jh) = std::env::var("JAVA_HOME") {
        if !jh.is_empty() {
            candidates.push(PathBuf::from(jh).join("bin").join(java_exe_name()));
        }
    }
    if let Ok(path) = std::env::var("PATH") {
        for dir in std::env::split_paths(&path) {
            candidates.push(dir.join(java_exe_name()));
        }
    }
    for root in common_roots() {
        // Look only at folders that look like a Java folder.
        let Ok(rd) = fs::read_dir(&root) else { continue };
        let mut checked_root = false;
        for e in rd.flatten() {
            let p = e.path();
            if !p.is_dir() {
                continue;
            }
            let direct = p.join("bin").join(java_exe_name());
            if direct.is_file() {
                candidates.push(direct.clone());
                checked_root = true;
            }
            let name = e.file_name().to_string_lossy().to_lowercase();
            let looks_java = name.contains("jdk")
                || name.contains("jre")
                || name.contains("java")
                || name.contains("temurin")
                || name.contains("adoptium")
                || name.contains("corretto")
                || name.contains("zulu")
                || name.contains("bellsoft")
                || name.contains("graalvm")
                || name.contains("microsoft")
                || name.contains("liberica")
                || name.contains("semeru");
            if looks_java {
                walk_for_java(&p, 4, &mut candidates);
            }
        }
        let _ = checked_root;
    }

    let mut out: Vec<DetectedJava> = Vec::new();
    let mut seen: HashSet<String> = HashSet::new();
    for c in candidates {
        if !c.is_file() {
            continue;
        }
        let s = c.to_string_lossy().to_string();
        let norm = s.to_lowercase().replace('/', "\\");
        if !seen.insert(norm) {
            continue;
        }
        if let Some((version, major)) = probe(&c) {
            out.push(DetectedJava {
                path: s,
                version,
                major,
            });
        }
    }
    out.sort_by(|a, b| b.major.cmp(&a.major).then(a.path.cmp(&b.path)));
    out
}

fn walk_for_java(dir: &Path, depth: u32, out: &mut Vec<PathBuf>) {
    if depth == 0 || out.len() > 120 {
        return;
    }
    let Ok(rd) = fs::read_dir(dir) else { return };
    for e in rd.flatten() {
        let p = e.path();
        if !p.is_dir() {
            continue;
        }
        let exe = p.join("bin").join(java_exe_name());
        if exe.is_file() {
            out.push(exe);
        }
        walk_for_java(&p, depth - 1, out);
    }
}

fn probe(path: &Path) -> Option<(String, u32)> {
    let mut cmd = Command::new(path);
    cmd.arg("-version");
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x08000000); // CREATE_NO_WINDOW
    }
    let out = cmd.output().ok()?;
    let text = format!(
        "{}{}",
        String::from_utf8_lossy(&out.stderr),
        String::from_utf8_lossy(&out.stdout)
    );
    let line = text.lines().find(|l| l.contains("version \""))?;
    let start = line.find("version \"")? + 9;
    let rest = &line[start..];
    let end = rest.find('"')?;
    let version = rest[..end].to_string();
    let major = parse_major(&version)?;
    Some((version, major))
}

fn parse_major(v: &str) -> Option<u32> {
    let mut parts = v.split(['.', '_', '-', '+']);
    let first = parts.next()?;
    if first == "1" {
        parts.next()?.parse().ok()
    } else {
        first.parse().ok()
    }
}

fn common_roots() -> Vec<PathBuf> {
    let mut roots: Vec<PathBuf> = Vec::new();
    let mut push = |p: PathBuf| {
        if p.is_dir() && !roots.contains(&p) {
            roots.push(p);
        }
    };
    if cfg!(windows) {
        for key in ["ProgramFiles", "ProgramW6432", "ProgramFiles(x86)"] {
            if let Ok(pf) = std::env::var(key) {
                push(PathBuf::from(&pf).join("Java"));
                push(PathBuf::from(&pf).join("Eclipse Adoptium"));
                push(PathBuf::from(&pf).join("AdoptOpenJDK"));
                push(PathBuf::from(&pf).join("Microsoft"));
                push(PathBuf::from(&pf).join("Zulu"));
                push(PathBuf::from(&pf).join("BellSoft"));
                push(PathBuf::from(&pf).join("Amazon Corretto"));
                push(PathBuf::from(&pf).join("OpenJDK"));
                push(PathBuf::from(&pf));
            }
        }
        if let Ok(la) = std::env::var("LOCALAPPDATA") {
            push(PathBuf::from(&la).join("Programs").join("Eclipse Adoptium"));
            push(PathBuf::from(&la)
                .join("Packages")
                .join("Microsoft.4297127D64EC6_8wekyb3d8bbwe")
                .join("LocalCache")
                .join("Local")
                .join("runtime"));
        }
        if let Ok(ad) = std::env::var("APPDATA") {
            push(PathBuf::from(&ad).join(".minecraft").join("runtime"));
        }
        push(PathBuf::from("C:/Program Files/Java"));
    } else if cfg!(target_os = "macos") {
        push(PathBuf::from("/Library/Java/JavaVirtualMachines"));
    } else {
        push(PathBuf::from("/usr/lib/jvm"));
        push(PathBuf::from("/usr/java"));
        if let Ok(home) = std::env::var("HOME") {
            push(PathBuf::from(&home).join(".sdkman").join("candidates").join("java"));
        }
    }
    roots
}

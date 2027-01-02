//! SigmaOS-tool — PATH executable inventory and classification.
//!
//! Scans PATH directories, identifies file type via shebang/magic,
//! and reports duplicate names (which resolution wins).
//! Inspired by `which`/debian `command-not-found` conventions.

#![forbid(unsafe_code)]
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum Kind {
    Script,  // #! shebang
    Binary,  // ELF magic
    Symlink, // resolved elsewhere
    Other,
}

#[derive(Debug, Clone)]
pub struct Tool {
    pub name: String,
    pub path: PathBuf,
    pub kind: Kind,
    pub interpreter: Option<String>, // shebang target
}

/// First bytes magic check.
pub fn classify(path: &Path) -> (Kind, Option<String>) {
    if path.is_symlink() {
        return (Kind::Symlink, None);
    }
    let Ok(mut f) = std::fs::File::open(path) else {
        return (Kind::Other, None);
    };
    use std::io::Read;
    let mut buf = [0u8; 256];
    let n = f.read(&mut buf).unwrap_or(0);
    let head = &buf[..n];
    if head.starts_with(b"#!") {
        let line = String::from_utf8_lossy(head);
        let interp = line
            .lines()
            .next()
            .map(|l| l[2..].split_whitespace().next().unwrap_or("").to_string())
            .filter(|s| !s.is_empty());
        (Kind::Script, interp)
    } else if head.starts_with(b"\x7fELF") {
        (Kind::Binary, None)
    } else {
        (Kind::Other, None)
    }
}

/// Scan a PATH string into a resolved tool map (first wins).
pub fn scan_path(path_var: &str) -> BTreeMap<String, Tool> {
    let mut map: BTreeMap<String, Tool> = BTreeMap::new();
    let mut shadows: BTreeMap<String, Vec<PathBuf>> = BTreeMap::new();
    for dir in path_var.split(':').filter(|d| !d.is_empty()) {
        let Ok(rd) = std::fs::read_dir(dir) else {
            continue;
        };
        for e in rd.flatten() {
            let p = e.path();
            let name = e.file_name().to_string_lossy().to_string();
            // executability check via metadata mode is unix-specific; try open+exec bit
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                let Ok(m) = e.metadata() else { continue };
                if m.permissions().mode() & 0o111 == 0 {
                    continue;
                }
            }
            #[cfg(not(unix))]
            let _ = &e;
            if map.contains_key(&name) {
                shadows.entry(name.clone()).or_default().push(p);
                continue;
            }
            let (kind, interp) = classify(&p);
            map.insert(
                name.clone(),
                Tool {
                    name,
                    path: p,
                    kind,
                    interpreter: interp,
                },
            );
        }
    }
    // stash shadows count in a side channel? return via helper
    let _ = shadows;
    map
}

/// Find shadowed duplicates: names appearing in multiple PATH dirs.
pub fn find_shadows(path_var: &str) -> Vec<(String, Vec<PathBuf>)> {
    let mut seen: BTreeMap<String, Vec<PathBuf>> = BTreeMap::new();
    for dir in path_var.split(':').filter(|d| !d.is_empty()) {
        let Ok(rd) = std::fs::read_dir(dir) else {
            continue;
        };
        for e in rd.flatten() {
            let p = e.path();
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                let Ok(m) = e.metadata() else { continue };
                if m.permissions().mode() & 0o111 == 0 {
                    continue;
                }
            }
            seen.entry(e.file_name().to_string_lossy().to_string())
                .or_default()
                .push(p);
        }
    }
    seen.into_iter().filter(|(_, v)| v.len() > 1).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn classifies_script() {
        let d = std::env::temp_dir().join("tool-cls");
        fs::create_dir_all(&d).unwrap();
        let f = d.join("myscript");
        fs::write(&f, "#!/bin/bash\necho hi\n").unwrap();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            fs::set_permissions(&f, fs::Permissions::from_mode(0o755)).unwrap();
        }
        let (k, i) = classify(&f);
        assert_eq!(k, Kind::Script);
        assert_eq!(i.as_deref(), Some("/bin/bash"));
        fs::remove_dir_all(&d).ok();
    }

    #[test]
    fn scan_finds_exe() {
        let d = std::env::temp_dir().join("tool-scan");
        fs::create_dir_all(&d).unwrap();
        let f = d.join("mytool");
        fs::write(&f, "#!/bin/sh\n").unwrap();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            fs::set_permissions(&f, fs::Permissions::from_mode(0o755)).unwrap();
        }
        let m = scan_path(&d.to_string_lossy());
        assert!(m.contains_key("mytool"));
        fs::remove_dir_all(&d).ok();
    }
}

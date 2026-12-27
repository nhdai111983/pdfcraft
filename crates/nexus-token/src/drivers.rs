//! Where token makers put their PKCS #11 drivers.

use std::path::{Path, PathBuf};

/// A driver found on this computer.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Driver {
    pub name: String,
    pub path: PathBuf,
}

/// File names that say who made the driver, in small letters: a start of the name and the maker.
/// A driver not listed here is chosen by its file.
const MAKERS: [(&str, &str); 14] = [
    ("vnptca", "VNPT-CA"),
    ("vnpt-ca", "VNPT-CA"),
    ("viettel", "Viettel-CA"),
    ("fptca", "FPT-CA"),
    ("fpt-ca", "FPT-CA"),
    ("bkavca", "BkavCA"),
    ("ca2_", "CA2 Nacencomm"),
    ("easyca", "EasyCA"),
    ("misa", "MISA eSign"),
    ("newtel", "NewTel-CA"),
    ("etpkcs11", "SafeNet eToken"),
    ("eps2003csp11", "ePass2003"),
    ("opensc-pkcs11", "OpenSC"),
    ("libsofthsm2", "SoftHSM"),
];

fn folders() -> Vec<PathBuf> {
    if cfg!(windows) {
        // The system folder alone: it takes an administrator to put a file there.
        std::env::var_os("SystemRoot").map(|r| PathBuf::from(r).join("System32")).into_iter().collect()
    } else if cfg!(target_os = "macos") {
        ["/usr/local/lib", "/Library/OpenSC/lib", "/opt/homebrew/lib"].map(PathBuf::from).to_vec()
    } else {
        ["/usr/lib/x86_64-linux-gnu", "/usr/lib/x86_64-linux-gnu/softhsm", "/usr/lib64", "/usr/lib/softhsm"].map(PathBuf::from).to_vec()
    }
}

fn maker(path: &Path) -> Option<&'static str> {
    let ext = path.extension()?.to_str()?;
    if ext != std::env::consts::DLL_EXTENSION && !ext.eq_ignore_ascii_case("dll") {
        return None;
    }
    let name = path.file_stem()?.to_str()?.to_ascii_lowercase();
    MAKERS.iter().find(|(start, _)| name.starts_with(start)).map(|(_, maker)| *maker)
}

/// The drivers in the system's folders, by name. Nothing is loaded to find them.
pub fn known() -> Vec<Driver> {
    let mut found: Vec<Driver> = Vec::new();
    for dir in folders() {
        let Ok(entries) = std::fs::read_dir(dir) else { continue };
        for path in entries.flatten().map(|e| e.path()) {
            let Some(maker) = maker(&path) else { continue };
            // The same file seen through two folders is one driver.
            let real = std::fs::canonicalize(&path).unwrap_or_else(|_| path.clone());
            if found.iter().any(|d| std::fs::canonicalize(&d.path).is_ok_and(|p| p == real)) {
                continue;
            }
            let file = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
            found.push(Driver { name: format!("{maker} ({file})"), path });
        }
    }
    found.sort_by(|a, b| a.name.cmp(&b.name));
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_libraries_of_known_makers_are_offered() {
        let lib = |stem: &str| PathBuf::from(format!("{stem}.{}", std::env::consts::DLL_EXTENSION));
        assert_eq!(maker(&lib("VNPTCA_p11_v8")), Some("VNPT-CA"));
        assert_eq!(maker(&lib("kernel32")), None);
        assert_eq!(maker(Path::new("viettel-ca.txt")), None);
    }
}

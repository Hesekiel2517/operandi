//! The Kits folder: finding installed kits, which ones are on, and
//! installing a kit from a zip or a folder (kits plan K1; docs/KITS.md).
//!
//! Every kit is one folder inside the Kits folder, named after its id,
//! with `kit.toml` at its top. Installing a kit never turns it on: a kit
//! can run programs, so the user turns it on themselves
//! (`operandi.kit.enable`), and that choice is kept in `kits.toml` beside
//! the Kits folder.
//!
//! **Bundled kits** ship inside the app (Hydra, 2026-11-29): the app vouches
//! for them, so they are on until the user turns one off, and `kits.toml`
//! keeps that choice in `disabled`. A kit the user installs with a bundled
//! kit's id replaces the bundled one (a newer version, say).
use crate::Result;
use crate::kit_manifest::{self, KitManifest, MANIFEST_FILE};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

/// A folder found in the Kits folder.
#[derive(Clone, Debug)]
pub struct FoundKit {
    pub dir: PathBuf,
    /// The checked manifest, or why the kit can't load. A kit with only an
    /// index.cfg (reference-style) gets a stand-in
    /// (`kit_reference::stand_in_manifest`).
    pub manifest: std::result::Result<KitManifest, String>,
    /// The port report of a folder with an index.cfg (kits phase 2).
    pub reference: Option<crate::kit_reference::PortReport>,
    /// Shipped inside the app ([`discover_all`]): on unless turned off.
    pub bundled: bool,
}

impl FoundKit {
    /// The kit's id, else its folder name.
    pub fn id(&self) -> String {
        match &self.manifest {
            Ok(m) => m.kit.id.clone(),
            Err(_) => self
                .dir
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default(),
        }
    }
}

/// Every kit folder in `kits_dir`, sorted by folder name. A folder whose
/// manifest is missing or wrong is listed with the reason; a second kit
/// with an id already found, or one in a folder not named after its id,
/// is listed as a problem too. A missing Kits folder means no kits.
///
/// A folder with an index.cfg is a reference-style kit too: read without
/// running anything, it brings its port report. With only an index.cfg
/// its id comes from there and its folder may have any name; unreadable
/// XML makes it "can't load" with the file and line.
pub fn discover(kits_dir: &Path) -> Vec<FoundKit> {
    let Ok(entries) = std::fs::read_dir(kits_dir) else {
        return Vec::new();
    };
    let mut dirs: Vec<PathBuf> = entries
        .filter_map(|e| e.ok())
        .map(|e| e.path())
        // Hidden folders (.DS_Store's siblings, half-done installs) aren't kits.
        .filter(|p| {
            p.is_dir()
                && !p
                    .file_name()
                    .is_some_and(|n| n.to_string_lossy().starts_with('.'))
        })
        .collect();
    dirs.sort();
    let mut ids = BTreeSet::new();
    dirs.into_iter()
        .map(|dir| {
            use crate::kit_reference::{self, INDEX_FILE};
            let has_index = dir.join(INDEX_FILE).is_file();
            let mut reference = None;
            let manifest = if has_index && !dir.join(MANIFEST_FILE).is_file() {
                kit_reference::read_folder(&dir, None).map(|report| {
                    let m = kit_reference::stand_in_manifest(&report);
                    reference = Some(report);
                    m
                })
            } else {
                KitManifest::read(&dir).and_then(|m| {
                    let folder = dir.file_name().map(|n| n.to_string_lossy().into_owned());
                    if folder.as_deref() != Some(m.kit.id.as_str()) {
                        return Err(format!(
                            "Kit \"{}\" must be in a folder named {}",
                            m.kit.id, m.kit.id
                        ));
                    }
                    if has_index {
                        reference = Some(kit_reference::read_folder(&dir, Some(&m))?);
                    }
                    Ok(m)
                })
            };
            let manifest = manifest.and_then(|m| {
                if !ids.insert(m.kit.id.clone()) {
                    return Err(format!("A second kit with id {}", m.kit.id));
                }
                Ok(m)
            });
            FoundKit {
                dir,
                manifest,
                reference,
                bundled: false,
            }
        })
        .collect()
}

/// The user's kits in `kits_dir`, then the app's bundled kits in
/// `bundled_dir` whose id no user kit has (an installed kit replaces the
/// bundled one with its id). A bundled folder that can't load is listed
/// with its reason, as a user kit is.
pub fn discover_all(kits_dir: &Path, bundled_dir: Option<&Path>) -> Vec<FoundKit> {
    let mut found = discover(kits_dir);
    let Some(bundled_dir) = bundled_dir else {
        return found;
    };
    let taken: BTreeSet<String> = found.iter().map(FoundKit::id).collect();
    for mut kit in discover(bundled_dir) {
        if taken.contains(&kit.id()) {
            continue;
        }
        kit.bundled = true;
        found.push(kit);
    }
    found
}

/// Which kits are on: `kits.toml` in the app's data folder.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct KitState {
    #[serde(default)]
    pub enabled: BTreeSet<String>,
    /// Bundled kits the user turned off (they are on otherwise).
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    pub disabled: BTreeSet<String>,
}

impl KitState {
    /// Whether `kit` is on: a bundled kit unless turned off, any other
    /// kit only once turned on.
    pub fn is_on(&self, kit: &FoundKit) -> bool {
        let id = kit.id();
        if kit.bundled {
            !self.disabled.contains(&id)
        } else {
            self.enabled.contains(&id)
        }
    }

    /// Turn `kit` on or off; false when it already was.
    pub fn set_on(&mut self, kit: &FoundKit, on: bool) -> bool {
        let id = kit.id();
        match (kit.bundled, on) {
            (true, true) => self.disabled.remove(&id),
            (true, false) => self.disabled.insert(id),
            (false, true) => self.enabled.insert(id),
            (false, false) => self.enabled.remove(&id),
        }
    }

    /// Read `path`; a missing or unreadable file means no kit is on (the
    /// safe answer for a file that says which programs may run).
    pub fn read(path: &Path) -> Self {
        std::fs::read_to_string(path)
            .ok()
            .and_then(|t| toml::from_str(&t).ok())
            .unwrap_or_default()
    }
    pub fn write(&self, path: &Path) -> Result<()> {
        let text = toml::to_string(self).map_err(|e| e.to_string())?;
        let header = "# Kits that are on (operandi.kit.enable / operandi.kit.disable).\n";
        operandi_files::write_atomic(path, format!("{header}{text}").as_bytes())
            .map_err(|e| format!("Can't save {}: {e}", path.display()))
    }
}

/// Largest kit zip read: helpers with big libraries (OpenCascade) are a
/// few hundred MB.
const MAX_KIT_ZIP: u64 = 2 * 1024 * 1024 * 1024;

/// Install the kit in `source` (a `.zip` or a kit folder) into
/// `kits_dir/<id>`. The manifest is checked first; a kit already there is
/// replaced only with `replace`. The kit is left off. Returns its id.
pub fn install(source: &Path, kits_dir: &Path, replace: bool) -> Result<String> {
    let files = if source.is_dir() {
        read_folder(source)?
    } else {
        let bytes = operandi_files::read_whole(source, MAX_KIT_ZIP)?;
        if !crate::interchange::zip::is_zip(&bytes) {
            return Err(format!(
                "{} is neither a kit folder nor a .zip",
                source.display()
            ));
        }
        unwrap_top_folder(crate::interchange::zip::read_with_modes(&bytes)?)
    };
    let manifest_text = files
        .iter()
        .find(|(name, ..)| name == MANIFEST_FILE)
        .map(|(_, bytes, _)| String::from_utf8_lossy(bytes).into_owned());
    let manifest = match manifest_text {
        Some(text) => KitManifest::parse(&text)?,
        // A reference-style kit: its id comes from its index.cfg.
        None if files
            .iter()
            .any(|(n, ..)| n == crate::kit_reference::INDEX_FILE) =>
        {
            let kit = crate::kit_reference::KitFiles::from_list(
                files
                    .iter()
                    .map(|(n, b, _)| (n.clone(), b.clone()))
                    .collect(),
            );
            let report = crate::kit_reference::read(&kit, None, std::env::consts::OS)?;
            crate::kit_reference::stand_in_manifest(&report)
        }
        None => {
            return Err(format!(
                "No {MANIFEST_FILE} or {} at the top of {}",
                crate::kit_reference::INDEX_FILE,
                source.display()
            ));
        }
    };
    for (name, ..) in &files {
        kit_manifest::check_inside(name)?;
    }
    let id = manifest.kit.id.clone();
    let dest = kits_dir.join(&id);
    if dest.exists() && !replace {
        return Err(format!(
            "Kit {id} is already installed; use replace:true to install over it"
        ));
    }
    // Write beside the destination, then swap it in, so a failed install
    // leaves the old kit as it was.
    std::fs::create_dir_all(kits_dir).map_err(|e| e.to_string())?;
    let staging = kits_dir.join(format!(".installing-{id}"));
    let _ = std::fs::remove_dir_all(&staging);
    let written = (|| -> Result<()> {
        for (name, bytes, mode) in &files {
            let path = staging.join(name);
            if let Some(parent) = path.parent() {
                std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
            }
            std::fs::write(&path, bytes).map_err(|e| format!("{}: {e}", path.display()))?;
            // #84: a program the helper runs (a bundled interpreter) keeps
            // the executable bits it had in the zip or the folder.
            if mode.is_some_and(|m| m & 0o111 != 0) {
                make_runnable(&path)?;
            }
        }
        // Entries made on Windows, or zipped without modes, carry none:
        // the declared helpers (importers' and renderers') are always
        // runnable.
        let helpers = manifest.importers.iter().map(|i| &i.helper);
        for table in helpers.chain(manifest.renderers.iter().map(|r| &r.helper)) {
            for helper in table.values() {
                make_runnable(&staging.join(helper))?;
            }
        }
        Ok(())
    })();
    if let Err(e) = written {
        let _ = std::fs::remove_dir_all(&staging);
        return Err(e);
    }
    if dest.exists() {
        std::fs::remove_dir_all(&dest).map_err(|e| format!("Can't replace {id}: {e}"))?;
    }
    std::fs::rename(&staging, &dest).map_err(|e| format!("Can't install {id}: {e}"))?;
    Ok(id)
}

/// A kit file: path inside the kit (with `/`), contents and Unix mode
/// (when the zip entry or the file system gives one).
type KitFile = crate::interchange::zip::Entry;

/// A kit zip may hold the kit at its top or inside one folder (as
/// zipping a folder does). Drops that folder from every name, and the
/// junk macOS adds to zips. A kit's top has its kit.toml or index.cfg.
pub(crate) fn unwrap_top_folder(files: Vec<KitFile>) -> Vec<KitFile> {
    let files: Vec<_> = files
        .into_iter()
        .filter(|(n, ..)| {
            !n.starts_with("__MACOSX/") && !n.ends_with(".DS_Store") && !n.ends_with('/')
        })
        .collect();
    if files
        .iter()
        .any(|(n, ..)| n == MANIFEST_FILE || n == crate::kit_reference::INDEX_FILE)
    {
        return files;
    }
    let top = files
        .first()
        .and_then(|(n, ..)| n.split_once('/'))
        .map(|(t, _)| format!("{t}/"));
    match top {
        Some(top) if files.iter().all(|(n, ..)| n.starts_with(&top)) => files
            .into_iter()
            .map(|(n, b, m)| (n[top.len()..].to_owned(), b, m))
            .collect(),
        _ => files,
    }
}

/// Names a folder install leaves out: version-control folders and
/// Finder litter. Other dot names stay (#84): Python wheels keep their
/// shared libraries in `.dylibs/`.
fn is_junk(name: &str) -> bool {
    matches!(
        name,
        ".DS_Store" | ".git" | ".gitignore" | ".gitattributes" | ".hg" | ".svn" | "__MACOSX"
    ) || name.starts_with("._")
}

/// Every file under `dir` as (relative path with `/`, contents, mode).
fn read_folder(dir: &Path) -> Result<Vec<KitFile>> {
    let mut out = Vec::new();
    let mut stack = vec![dir.to_path_buf()];
    while let Some(d) = stack.pop() {
        for entry in std::fs::read_dir(&d).map_err(|e| format!("{}: {e}", d.display()))? {
            let path = entry.map_err(|e| e.to_string())?.path();
            let name = path.file_name().map(|n| n.to_string_lossy().into_owned());
            if name.as_deref().is_some_and(is_junk) {
                continue;
            }
            if path.is_dir() {
                stack.push(path);
            } else {
                let rel = path
                    .strip_prefix(dir)
                    .map_err(|e| e.to_string())?
                    .components()
                    .map(|c| c.as_os_str().to_string_lossy().into_owned())
                    .collect::<Vec<_>>()
                    .join("/");
                let bytes = std::fs::read(&path).map_err(|e| format!("{}: {e}", path.display()))?;
                out.push((rel, bytes, unix_mode(&path)));
            }
        }
    }
    out.sort();
    Ok(out)
}

#[cfg(unix)]
fn unix_mode(path: &Path) -> Option<u32> {
    use std::os::unix::fs::PermissionsExt;
    std::fs::metadata(path).ok().map(|m| m.permissions().mode())
}

#[cfg(not(unix))]
fn unix_mode(_path: &Path) -> Option<u32> {
    None
}

#[cfg(unix)]
fn make_runnable(path: &Path) -> Result<()> {
    use std::os::unix::fs::PermissionsExt;
    if !path.is_file() {
        // A helper for another platform needn't be in this zip.
        return Ok(());
    }
    let mut perms = std::fs::metadata(path)
        .map_err(|e| e.to_string())?
        .permissions();
    perms.set_mode(perms.mode() | 0o755);
    std::fs::set_permissions(path, perms).map_err(|e| format!("{}: {e}", path.display()))
}

#[cfg(not(unix))]
fn make_runnable(_path: &Path) -> Result<()> {
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    const MANIFEST: &str = "[kit]\nid = \"zipped\"\nname = \"Zipped\"\nversion = \"1\"\napi_version = 1\nlicence = \"MIT\"\n";

    fn temp(tag: &str) -> PathBuf {
        let dir =
            std::env::temp_dir().join(format!("operandi-kitzip-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn a_zip_installs_with_or_without_a_top_folder() {
        let root = temp("both");
        for (n, prefix) in ["", "zipped-1.0-macos/"].iter().enumerate() {
            let names = [
                format!("{prefix}kit.toml"),
                format!("{prefix}data/readme.txt"),
            ];
            let zip = crate::interchange::zip::write(&[
                (names[0].as_str(), MANIFEST.as_bytes()),
                (names[1].as_str(), b"hello".as_slice()),
                ("__MACOSX/._kit.toml", b"junk".as_slice()),
            ])
            .unwrap();
            let path = root.join(format!("kit{n}.zip"));
            std::fs::write(&path, zip).unwrap();
            let kits = root.join(format!("Kits{n}"));
            assert_eq!(install(&path, &kits, false).unwrap(), "zipped");
            assert_eq!(
                std::fs::read(kits.join("zipped/data/readme.txt")).unwrap(),
                b"hello"
            );
            assert!(!kits.join("zipped/__MACOSX").exists());
        }
    }

    #[test]
    fn a_zip_entry_outside_the_kit_is_refused() {
        let root = temp("escape");
        let zip = crate::interchange::zip::write(&[
            ("kit.toml", MANIFEST.as_bytes()),
            ("../evil.txt", b"x".as_slice()),
        ])
        .unwrap();
        let path = root.join("kit.zip");
        std::fs::write(&path, zip).unwrap();
        let e = install(&path, &root.join("Kits"), false).unwrap_err();
        assert!(e.contains("inside the kit folder"), "{e}");
        assert!(!root.join("evil.txt").exists());
        assert!(!root.join("Kits/zipped").exists());
    }

    #[cfg(unix)]
    fn runnable(path: &Path) -> bool {
        use std::os::unix::fs::PermissionsExt;
        std::fs::metadata(path).unwrap().permissions().mode() & 0o111 != 0
    }

    #[cfg(unix)]
    #[test]
    fn a_zip_keeps_the_executable_bits_it_was_made_with() {
        // #84: the helper's launcher runs a bundled interpreter, which must
        // stay runnable though the manifest doesn't name it.
        let root = temp("modes");
        let zip = crate::interchange::zip::write_with_modes(&[
            ("kit.toml", MANIFEST.as_bytes(), Some(0o100644)),
            (
                "bin/python/bin/python3",
                b"#!/bin/sh\n".as_slice(),
                Some(0o100755),
            ),
            ("bin/python/lib/site.py", b"".as_slice(), Some(0o100644)),
            ("data/readme.txt", b"hi".as_slice(), None),
        ])
        .unwrap();
        let path = root.join("kit.zip");
        std::fs::write(&path, zip).unwrap();
        let kits = root.join("Kits");
        install(&path, &kits, false).unwrap();
        let kit = kits.join("zipped");
        assert!(runnable(&kit.join("bin/python/bin/python3")));
        assert!(!runnable(&kit.join("bin/python/lib/site.py")));
        assert!(!runnable(&kit.join("data/readme.txt")));
    }

    #[test]
    fn a_folder_install_keeps_dot_folders_but_not_junk() {
        // #84: wheels keep their libraries in `.dylibs/`.
        let root = temp("dots");
        let src = root.join("src");
        let libs = src.join("bin/python/lib/numpy/.dylibs");
        std::fs::create_dir_all(&libs).unwrap();
        std::fs::create_dir_all(src.join(".git")).unwrap();
        std::fs::write(src.join("kit.toml"), MANIFEST).unwrap();
        std::fs::write(libs.join("libgfortran.dylib"), b"lib").unwrap();
        std::fs::write(src.join(".git/HEAD"), b"ref").unwrap();
        std::fs::write(src.join(".DS_Store"), b"x").unwrap();
        std::fs::write(src.join("bin/._kit.toml"), b"x").unwrap();
        let kits = root.join("Kits");
        install(&src, &kits, false).unwrap();
        let kit = kits.join("zipped");
        assert!(
            kit.join("bin/python/lib/numpy/.dylibs/libgfortran.dylib")
                .is_file()
        );
        assert!(!kit.join(".git").exists());
        assert!(!kit.join(".DS_Store").exists());
        assert!(!kit.join("bin/._kit.toml").exists());
    }

    #[cfg(unix)]
    #[test]
    fn a_folder_install_keeps_executable_bits() {
        use std::os::unix::fs::PermissionsExt;
        let root = temp("folder-modes");
        let src = root.join("src");
        std::fs::create_dir_all(src.join("bin")).unwrap();
        std::fs::write(src.join("kit.toml"), MANIFEST).unwrap();
        let tool = src.join("bin/tool");
        std::fs::write(&tool, b"#!/bin/sh\n").unwrap();
        std::fs::set_permissions(&tool, std::fs::Permissions::from_mode(0o755)).unwrap();
        let kits = root.join("Kits");
        install(&src, &kits, false).unwrap();
        assert!(runnable(&kits.join("zipped/bin/tool")));
        assert!(!runnable(&kits.join("zipped/kit.toml")));
    }
}

//! A kit's manifest, `kit.toml` (kits plan K1; docs/KITS.md).
//!
//! A kit is a folder with a `kit.toml` at its top. The manifest says who
//! the kit is (its id, which is also its command namespace), which kit
//! contract it was written for ([`KIT_API_VERSION`]) and what it adds.
//! Contract version 1 adds file importers run by a helper program
//! ([`ImporterDecl`]); version 2 adds commands made of command lines
//! (`kit_commands::CommandDecl`) and UI described as data: entries in the
//! Kits menu ([`MenuDecl`]) and panels ([`PanelDecl`]); version 3 adds
//! outside renderers run by a helper program ([`RendererDecl`],
//! `kit_render`); later versions add more kinds of parts.
//!
//! The manifest is strict: an unknown field is refused, so a typo shows
//! up when the kit is loaded rather than as a part that silently does
//! nothing. A kit written for a newer contract is refused with a message
//! saying which Operandi it needs, never half-loaded.
use crate::Result;
use serde::Deserialize;
use std::collections::BTreeMap;
use std::path::{Component, Path};

/// The kit contract this build speaks. A kit names the version it was
/// written for in `api_version`; one newer than this is refused.
///
/// Bump it only when a manifest field or the helper protocol changes
/// meaning (adding an optional field doesn't). Version 1: `[kit]` and
/// `[[importer]]`, helper protocol 1 (docs/KITS.md). Version 2 adds
/// `[[command]]` (`kit_commands`), `[[menu]]` and `[[panel]]`; version 3
/// adds `[[renderer]]` and helper protocol 2 (`kit_render`,
/// docs/RENDER_SNAPSHOT.md). API 1 and 2 kits load as before.
pub const KIT_API_VERSION: u32 = 3;

/// The first kit API with `[[renderer]]`.
pub const RENDERER_API: u32 = 3;

/// The manifest's file name, at the top of the kit's folder.
pub const MANIFEST_FILE: &str = "kit.toml";

/// Longest kit id: it is also a command namespace.
const MAX_ID_LEN: usize = 32;

/// Formats a helper may hand back: built-in readers whose files carry
/// their own units (OBJ and STL don't, so the user's File I/O units would
/// rescale them).
pub const HELPER_OUTPUTS: [&str; 8] = ["glb", "gltf", "ply", "fbx", "usd", "usda", "usdc", "usdz"];

/// Platform keys a `[importer.helper]` table may use, as
/// `<os>-<arch>` from Rust's `std::env::consts`, plus `any` for a helper
/// that runs everywhere (a script with a `#!` line).
pub const PLATFORMS: [&str; 7] = [
    "any",
    "linux-aarch64",
    "linux-x86_64",
    "macos-aarch64",
    "macos-x86_64",
    "windows-aarch64",
    "windows-x86_64",
];

/// This machine's platform key (`macos-aarch64`).
pub fn this_platform() -> String {
    format!("{}-{}", std::env::consts::OS, std::env::consts::ARCH)
}

/// A parsed, checked `kit.toml`.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct KitManifest {
    pub kit: KitInfo,
    /// File types the kit can import (`[[importer]]` tables).
    #[serde(default, rename = "importer")]
    pub importers: Vec<ImporterDecl>,
    /// Commands the kit adds (`[[command]]` tables, kit API 2).
    #[serde(default, rename = "command")]
    pub commands: Vec<crate::kit_commands::CommandDecl>,
    /// Entries in the Kits menu (`[[menu]]`, kit API 2).
    #[serde(default, rename = "menu")]
    pub menus: Vec<MenuDecl>,
    /// Panels described as forms (`[[panel]]`, kit API 2; KIT-4).
    #[serde(default, rename = "panel")]
    pub panels: Vec<PanelDecl>,
    /// Outside renderers the kit adds (`[[renderer]]` tables, kit API 3).
    #[serde(default, rename = "renderer")]
    pub renderers: Vec<RendererDecl>,
}

/// The top-level menu kit entries go in. A `[[menu]]` path starting with
/// it, or with no top menu at all, lands there.
pub const KITS_MENU: &str = "Kits";

/// Operandi's own top-level menus: kits don't add to them yet (a kit's
/// entries go in the Kits menu), so a path starting with one is refused
/// rather than quietly moved.
const BUILT_IN_MENUS: [&str; 14] = [
    "File", "Edit", "Select", "Item", "Geometry", "Texture", "Tools", "View", "Layout", "Animate",
    "Render", "Window", "System", "Help",
];

/// One `[[menu]]`: an entry in the Kits menu running a command line
/// (`Kits > Toy > Add Pair`).
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MenuDecl {
    /// Submenus and the entry's label, split by `/`
    /// (`Kits/Toy/Add Pair`; the leading `Kits/` may be left out).
    pub path: String,
    /// The line it runs: one of the kit's `[[command]]`s or an Operandi
    /// command, with arguments.
    pub command: String,
    /// A suggested key; checked and kept, not used yet (shortcuts come
    /// from the Input Map).
    #[serde(default)]
    pub key: Option<String>,
    /// A separator above the entry.
    #[serde(default)]
    pub separator_before: bool,
}

impl MenuDecl {
    /// The submenus under the Kits menu, then the entry's label.
    pub fn segments(&self) -> Vec<&str> {
        let mut parts: Vec<&str> = self.path.split('/').map(str::trim).collect();
        if parts.len() > 1 && parts[0] == KITS_MENU {
            parts.remove(0);
        }
        parts
    }
}

/// One `[[panel]]`: a form the app draws for the kit (KIT-4: kits
/// describe forms, never pixels). Listed under Layout > Windows/Palettes.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PanelDecl {
    /// lowerCamelCase letters and digits (`tools`); the panel's full id is
    /// `<kit id>.<id>`.
    pub id: String,
    /// The window's title.
    pub label: String,
    /// A status line at the top with this text, until
    /// `operandi.kit.panelSet ... key:status` sets another.
    #[serde(default)]
    pub status: Option<String>,
    /// Its values, top to bottom.
    #[serde(default, rename = "field")]
    pub fields: Vec<PanelField>,
    /// Buttons under the values.
    #[serde(default, rename = "button")]
    pub buttons: Vec<PanelButton>,
}

/// One `[[panel.field]]`: a value and how the panel shows it.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PanelField {
    /// Its name, also the argument it fills on a button's command (`first`).
    pub key: String,
    pub label: String,
    /// One of [`PANEL_FIELD_KINDS`].
    pub kind: String,
    /// The default; the kind's own default when left out.
    #[serde(default)]
    pub default: Option<toml::Value>,
    /// `count`: the range (default 0 to 1000).
    #[serde(default)]
    pub min: Option<u32>,
    #[serde(default)]
    pub max: Option<u32>,
    /// `choice`: the names (the value is the index).
    #[serde(default)]
    pub choices: Vec<String>,
}

/// What a `[[panel.field]]` kind may be.
pub const PANEL_FIELD_KINDS: [&str; 8] = [
    "distance", "angle", "percent", "number", "count", "choice", "check", "text",
];

/// One `[[panel.button]]`: runs `command`, adding the panel's values for
/// the arguments that command takes.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PanelButton {
    pub label: String,
    pub command: String,
}

/// The panel value key the status line answers to.
pub const PANEL_STATUS: &str = "status";

/// Longest panel id.
const MAX_PANEL_ID: usize = 32;

/// The `[kit]` table.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct KitInfo {
    /// Lower-case letters, digits and `_`, starting with a letter
    /// (`step_import`). It is the kit's command namespace and the folder
    /// it installs into, and scenes name it in kit items.
    pub id: String,
    /// The name people see (`STEP Import`).
    pub name: String,
    /// The kit's own version, shown in the kit list (`0.3.1`).
    pub version: String,
    /// The kit contract it was written for ([`KIT_API_VERSION`]).
    pub api_version: u32,
    /// An SPDX licence expression (`GPL-3.0-or-later`). A helper program
    /// may use any licence; see docs/KITS.md.
    pub licence: String,
    #[serde(default)]
    pub authors: Vec<String>,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub homepage: Option<String>,
}

/// One `[[importer]]`: a file type the kit's helper program turns into a
/// file Operandi reads itself.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ImporterDecl {
    /// What the file type is called in the Import dialog (`STEP files`).
    pub label: String,
    /// Extensions without the dot, lower case (`["step", "stp"]`).
    pub extensions: Vec<String>,
    /// What the helper writes: one of [`HELPER_OUTPUTS`].
    pub output: String,
    /// Seconds before a helper that hasn't finished is stopped.
    #[serde(default = "default_timeout")]
    pub timeout_seconds: u64,
    /// The helper program per platform ([`PLATFORMS`]), as a path inside
    /// the kit folder (`bin/macos-aarch64/step-helper`).
    pub helper: BTreeMap<String, String>,
}

fn default_timeout() -> u64 {
    600
}

/// One `[[renderer]]` (kit API 3): an outside renderer the kit's helper
/// program runs, one process per frame, reading a render snapshot
/// (docs/RENDER_SNAPSHOT.md) and writing pictures back (`kit_render`).
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RendererDecl {
    /// Its id within the kit, shaped like a kit id; the full id is
    /// `<kit id>.<name>` (`moonray.moonray`).
    pub name: String,
    /// What the Render item's Renderer choice shows (`MoonRay`).
    pub label: String,
    /// The scene form the helper reads: only `ors` (the default) so far;
    /// `usd` is reserved.
    #[serde(default = "default_snapshot")]
    pub snapshot: String,
    /// The outputs it can make, from [`crate::render_snapshot::OUTPUT_NAMES`];
    /// `combined` is always implied.
    #[serde(default = "default_outputs")]
    pub outputs: Vec<String>,
    /// Seconds one frame may take before the helper is stopped.
    #[serde(default = "default_render_timeout")]
    pub timeout_seconds: u64,
    /// Seconds a cancelled helper gets to write what it has and exit.
    #[serde(default = "default_cancel_grace")]
    pub cancel_grace_seconds: u64,
    /// The helper lists its renderers itself (`<helper> list`,
    /// `kit_render::discover`): each one it lists becomes a Renderer
    /// entry, with the settings and outputs it declares. This entry's
    /// own name, label and outputs stand in when the list can't be read.
    #[serde(default)]
    pub discover: bool,
    /// The helper program per platform, as for `[importer.helper]`.
    pub helper: BTreeMap<String, String>,
}

fn default_snapshot() -> String {
    "ors".into()
}
fn default_outputs() -> Vec<String> {
    vec!["combined".into()]
}
fn default_render_timeout() -> u64 {
    MAX_TIMEOUT
}
fn default_cancel_grace() -> u64 {
    5
}

/// Longest a renderer may ask for per frame: 7 days.
const MAX_RENDER_TIMEOUT: u64 = 7 * MAX_TIMEOUT;
/// Longest cancel grace: a minute.
const MAX_CANCEL_GRACE: u64 = 60;

impl RendererDecl {
    /// The helper for `platform`, else the `any` one.
    pub fn helper_for(&self, platform: &str) -> Option<&str> {
        self.helper
            .get(platform)
            .or_else(|| self.helper.get("any"))
            .map(String::as_str)
    }

    /// The outputs it makes, `combined` first and each once.
    pub fn output_names(&self) -> Vec<String> {
        let mut out = vec!["combined".to_owned()];
        for o in &self.outputs {
            if !out.contains(o) {
                out.push(o.clone());
            }
        }
        out
    }

    fn check(&self, api_version: u32) -> Result<()> {
        let who = format!("Renderer \"{}\"", self.name);
        if api_version < RENDERER_API {
            return Err(format!(
                "{who}: renderers need kit API {RENDERER_API} (api_version = {RENDERER_API})"
            ));
        }
        if !id_shaped(&self.name) {
            return Err(format!(
                "{who}: name must be 1 to {MAX_ID_LEN} lower-case letters, digits or _, starting with a letter"
            ));
        }
        if self.label.trim().is_empty() {
            return Err(format!("{who} needs a label"));
        }
        match self.snapshot.as_str() {
            "ors" => {}
            "usd" => {
                return Err(format!(
                    "{who}: snapshot = \"usd\" isn't available yet; use \"ors\""
                ));
            }
            other => {
                return Err(format!("{who}: snapshot must be \"ors\", not \"{other}\""));
            }
        }
        for o in &self.outputs {
            if !crate::render_snapshot::OUTPUT_NAMES.contains(&o.as_str()) {
                return Err(format!(
                    "{who}: unknown output \"{o}\" (outputs come from: {})",
                    crate::render_snapshot::OUTPUT_NAMES.join(", ")
                ));
            }
        }
        if self.timeout_seconds == 0 || self.timeout_seconds > MAX_RENDER_TIMEOUT {
            return Err(format!(
                "{who}: timeout_seconds must be 1 to {MAX_RENDER_TIMEOUT}"
            ));
        }
        if self.cancel_grace_seconds > MAX_CANCEL_GRACE {
            return Err(format!(
                "{who}: cancel_grace_seconds must be 0 to {MAX_CANCEL_GRACE}"
            ));
        }
        if self.helper.is_empty() {
            return Err(format!("{who} names no helper"));
        }
        check_helpers(&self.helper)
    }
}

/// Longest wait a manifest may ask for: a day.
const MAX_TIMEOUT: u64 = 24 * 60 * 60;

impl ImporterDecl {
    /// The helper for `platform`, else the `any` one.
    pub fn helper_for(&self, platform: &str) -> Option<&str> {
        self.helper
            .get(platform)
            .or_else(|| self.helper.get("any"))
            .map(String::as_str)
    }
}

impl KitManifest {
    /// Read and check a manifest's text.
    pub fn parse(text: &str) -> Result<Self> {
        // Look at api_version first, so a kit for a newer contract gets
        // "needs a newer Operandi" rather than an unknown-field error.
        if let Ok(table) = text.parse::<toml::Table>()
            && let Some(v) = table
                .get("kit")
                .and_then(|k| k.get("api_version"))
                .and_then(toml::Value::as_integer)
            && v > i64::from(KIT_API_VERSION)
        {
            return Err(format!(
                "This kit needs kit API {v}; this Operandi has API {KIT_API_VERSION}. Update Operandi to use it."
            ));
        }
        let manifest: KitManifest =
            toml::from_str(text).map_err(|e| format!("{MANIFEST_FILE}: {}", e.message()))?;
        manifest.check()?;
        Ok(manifest)
    }

    /// Read and check `<dir>/kit.toml`.
    pub fn read(dir: &Path) -> Result<Self> {
        let path = dir.join(MANIFEST_FILE);
        let text = std::fs::read_to_string(&path)
            .map_err(|e| format!("Can't read {}: {e}", path.display()))?;
        Self::parse(&text)
    }

    fn check(&self) -> Result<()> {
        let k = &self.kit;
        check_id(&k.id)?;
        if k.api_version == 0 {
            return Err("api_version starts at 1".into());
        }
        for (field, value) in [
            ("name", &k.name),
            ("version", &k.version),
            ("licence", &k.licence),
        ] {
            if value.trim().is_empty() {
                return Err(format!("[kit] needs a {field}"));
            }
        }
        let mut seen = std::collections::BTreeSet::new();
        for imp in &self.importers {
            if imp.label.trim().is_empty() {
                return Err("An [[importer]] needs a label".into());
            }
            if imp.extensions.is_empty() {
                return Err(format!("Importer \"{}\" lists no extensions", imp.label));
            }
            for ext in &imp.extensions {
                check_extension(ext)?;
                if !seen.insert(ext.as_str()) {
                    return Err(format!(".{ext} is listed by two importers"));
                }
            }
            if !HELPER_OUTPUTS.contains(&imp.output.as_str()) {
                return Err(format!(
                    "Importer \"{}\": output must be one of {}",
                    imp.label,
                    HELPER_OUTPUTS.join(", ")
                ));
            }
            if imp.timeout_seconds == 0 || imp.timeout_seconds > MAX_TIMEOUT {
                return Err(format!(
                    "Importer \"{}\": timeout_seconds must be 1 to {MAX_TIMEOUT}",
                    imp.label
                ));
            }
            if imp.helper.is_empty() {
                return Err(format!("Importer \"{}\" names no helper", imp.label));
            }
            check_helpers(&imp.helper)?;
        }
        let mut names = std::collections::BTreeSet::new();
        for r in &self.renderers {
            r.check(k.api_version)?;
            if !names.insert(r.name.as_str()) {
                return Err(format!("Two renderers are named \"{}\"", r.name));
            }
        }
        crate::kit_commands::check_decls(k.api_version, &self.commands)?;
        if (!self.menus.is_empty() || !self.panels.is_empty()) && k.api_version < 2 {
            return Err(format!(
                "[[menu]] and [[panel]] need kit API 2 (this kit says api_version = {})",
                k.api_version
            ));
        }
        self.check_menus()?;
        self.check_panels()
    }

    /// A `[[menu]]` command or `[[panel.button]]` line: one of the kit's
    /// own `[[command]]`s or an Operandi command.
    fn check_line(&self, line: &str, what: &str) -> Result<()> {
        let head = line
            .split_whitespace()
            .next()
            .ok_or(format!("{what} needs a command"))?;
        if self
            .commands
            .iter()
            .any(|c| c.name.eq_ignore_ascii_case(head))
            || crate::command_registry::find(head).is_some()
        {
            return Ok(());
        }
        Err(format!(
            "{what}: {head} is neither one of this kit's [[command]]s nor an Operandi command"
        ))
    }

    fn check_menus(&self) -> Result<()> {
        let mut paths = std::collections::BTreeSet::new();
        for m in &self.menus {
            let parts = m.segments();
            if parts.iter().any(|p| p.is_empty()) {
                return Err(format!(
                    "Menu \"{}\": every part of the path needs a name (Kits/Toy/Add Pair)",
                    m.path
                ));
            }
            if BUILT_IN_MENUS.contains(&parts[0]) {
                return Err(format!(
                    "Menu \"{}\": kits add entries to the {KITS_MENU} menu only",
                    m.path
                ));
            }
            if parts.len() > 4 {
                return Err(format!(
                    "Menu \"{}\" is nested too deep (at most 3 submenus)",
                    m.path
                ));
            }
            if !paths.insert(parts.join("/")) {
                return Err(format!("Menu \"{}\" is listed twice", m.path));
            }
            self.check_line(&m.command, &format!("Menu \"{}\"", m.path))?;
            if let Some(key) = &m.key
                && (key.trim().is_empty() || key.len() > 32)
            {
                return Err(format!("Menu \"{}\": key \"{key}\" isn't a key", m.path));
            }
        }
        Ok(())
    }

    fn check_panels(&self) -> Result<()> {
        let mut ids = std::collections::BTreeSet::new();
        for p in &self.panels {
            let shaped = !p.id.is_empty()
                && p.id.len() <= MAX_PANEL_ID
                && p.id.starts_with(|ch: char| ch.is_ascii_lowercase())
                && p.id.chars().all(|ch| ch.is_ascii_alphanumeric());
            if !shaped {
                return Err(format!(
                    "Panel \"{}\" must be 1 to {MAX_PANEL_ID} letters and digits, starting lower case",
                    p.id
                ));
            }
            if !ids.insert(p.id.as_str()) {
                return Err(format!("Panel {} is listed twice", p.id));
            }
            if p.label.trim().is_empty() {
                return Err(format!("Panel {} needs a label", p.id));
            }
            let owner = format!("Panel {}", p.id);
            let mut keys = std::collections::BTreeSet::new();
            for f in &p.fields {
                let named = f.key.starts_with(|c: char| c.is_ascii_alphabetic())
                    && f.key.chars().all(|c| c.is_ascii_alphanumeric() || c == '_');
                if !named {
                    return Err(format!(
                        "{owner}: value \"{}\" must be letters, digits or _, starting with a letter",
                        f.key
                    ));
                }
                if f.key == PANEL_STATUS {
                    return Err(format!(
                        "{owner}: \"{PANEL_STATUS}\" is the status line's name; call the value something else"
                    ));
                }
                if !keys.insert(f.key.as_str()) {
                    return Err(format!("{owner}: value {} is listed twice", f.key));
                }
                if !PANEL_FIELD_KINDS.contains(&f.kind.as_str()) {
                    return Err(format!(
                        "{owner}: {} has kind \"{}\"; use one of {}",
                        f.key,
                        f.kind,
                        PANEL_FIELD_KINDS.join(", ")
                    ));
                }
                if f.kind == "choice" && f.choices.is_empty() {
                    return Err(format!("{owner}: choice {} lists no choices", f.key));
                }
                if crate::kit_panel::default_value(f).is_err() {
                    return Err(format!(
                        "{owner}: the default of {} doesn't fit a {}",
                        f.key, f.kind
                    ));
                }
            }
            if p.fields.is_empty() && p.buttons.is_empty() && p.status.is_none() {
                return Err(format!(
                    "{owner} shows nothing: give it a field, a button or a status"
                ));
            }
            for b in &p.buttons {
                if b.label.trim().is_empty() {
                    return Err(format!("{owner}: a button needs a label"));
                }
                self.check_line(&b.command, &format!("{owner} button {}", b.label))?;
            }
        }
        Ok(())
    }
}

/// A `[*.helper]` table's platform keys and paths.
fn check_helpers(helper: &BTreeMap<String, String>) -> Result<()> {
    for (platform, path) in helper {
        if !PLATFORMS.contains(&platform.as_str()) {
            return Err(format!(
                "Unknown helper platform \"{platform}\" (use {})",
                PLATFORMS.join(", ")
            ));
        }
        check_inside(path)?;
    }
    Ok(())
}

/// Lower-case letters, digits and `_`, starting with a letter, at most
/// [`MAX_ID_LEN`] long: the shape of kit ids and renderer names.
fn id_shaped(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= MAX_ID_LEN
        && id.starts_with(|c: char| c.is_ascii_lowercase())
        && id
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_')
}

/// A kit id: lower-case letters, digits and `_`, starting with a letter,
/// not one of Operandi's own command namespaces.
pub fn check_id(id: &str) -> Result<()> {
    if !id_shaped(id) {
        return Err(format!(
            "Kit id \"{id}\" must be 1 to {MAX_ID_LEN} lower-case letters, digits or _, starting with a letter"
        ));
    }
    let built_in = crate::command_runtime::ALWAYS_RESERVED.contains(&id)
        || crate::command_registry::COMMANDS.iter().any(|e| {
            e.name
                .split_once('.')
                .is_some_and(|(head, _)| head.eq_ignore_ascii_case(id))
        });
    if built_in {
        return Err(format!(
            "Kit id \"{id}\" is one of Operandi's own command namespaces"
        ));
    }
    Ok(())
}

fn check_extension(ext: &str) -> Result<()> {
    let shaped = !ext.is_empty()
        && ext.len() <= 16
        && ext
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit());
    if !shaped {
        return Err(format!(
            "Extension \"{ext}\" must be lower-case letters and digits, without the dot"
        ));
    }
    // KIT-1: one table built-ins and kits share; in contract 1 a kit adds
    // new file types and can't take over a built-in one.
    if crate::interchange::IMPORT_EXTENSIONS.contains(&ext) || ext == "opscene" || ext == "lxo" {
        return Err(format!(".{ext} files are read by Operandi itself"));
    }
    Ok(())
}

/// A relative path that stays inside the kit's folder.
pub(crate) fn check_inside(path: &str) -> Result<()> {
    let p = Path::new(path);
    let inside = !path.is_empty()
        && !path.contains('\\')
        && p.components().all(|c| matches!(c, Component::Normal(_)));
    if inside {
        Ok(())
    } else {
        Err(format!(
            "\"{path}\" must be a path inside the kit folder, with / between folders"
        ))
    }
}

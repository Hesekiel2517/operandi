//! Renderers added by kits, and helper protocol 2 that runs them (renderer
//! kits slice A; KIT-1..KIT-4; docs/guide/src/kits/renderers.md).
//!
//! One table holds every renderer the Render item's Renderer choice
//! offers: the built-in ones ([`BUILT_IN`]) and those of the kits that are
//! on. It is replaced as a whole when kits load or turn on or off
//! ([`load`], [`set_kit_renderers`]). A scene naming a renderer that isn't
//! in the table still opens and saves the name unchanged (KIT-1); Render
//! refuses ([`check`]).
//!
//! For each frame Operandi writes a render snapshot folder
//! (`render_snapshot`) and runs, in the kit's folder,
//!
//! ```text
//! <helper> render <snapshot folder> <output folder>
//! ```
//!
//! with `OPERANDI_KIT_PROTOCOL=2`, `OPERANDI_KIT_DIR`,
//! `OPERANDI_RENDER_FRAME` and `OPERANDI_KIT_CACHE` (a folder the kit keeps
//! between renders, for converted textures and the like). The helper
//! writes `combined.exr` (or `combined.png`) and `<output>.exr` for the
//! other outputs asked for, reports on stdout (`note:`, `progress:`,
//! `status:`, `picture:` lines) and exits 0 ([`run_frame`]).
use crate::Result;
use crate::kit_folder::{FoundKit, KitState};
use crate::kit_manifest::this_platform;
use std::io::BufRead;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::RwLock;
use std::time::{Duration, Instant};

/// The helper protocol renderers speak (kit API 3).
pub const HELPER_PROTOCOL: u32 = 2;

/// Built-in renderers: (id, label). A kit renderer's id always has a dot
/// in it (`<kit>.<name>`), so it can't take one of these.
pub const BUILT_IN: [(&str, &str); 1] = [("cycles", "Cycles")];

/// The renderer a scene uses unless it says otherwise.
pub const DEFAULT: &str = "cycles";

/// The cancel request a helper polls for, in its output folder.
pub const CANCEL_FILE: &str = ".cancel";

/// Set to 1 to keep each render's snapshot and output folders (for kit
/// debugging); the render's notes say where they are.
pub const KEEP_ENV: &str = "OPERANDI_KEEP_RENDER_SNAPSHOT";

/// A renderer a turned-on kit adds.
#[derive(Clone, Debug, PartialEq)]
pub struct KitRenderer {
    /// `<kit id>.<name>`: what scenes store.
    pub id: String,
    pub kit_id: String,
    pub kit_name: String,
    pub kit_dir: PathBuf,
    pub label: String,
    /// What it makes, `combined` first (`RendererDecl::output_names`).
    pub outputs: Vec<String>,
    /// The helper program; `None` when the kit has none for this computer.
    pub helper: Option<PathBuf>,
    pub timeout: Duration,
    pub cancel_grace: Duration,
    /// Kept between renders for the kit's own use (`OPERANDI_KIT_CACHE`).
    pub cache_dir: PathBuf,
}

impl KitRenderer {
    /// What the Renderer choice shows.
    pub fn choice_label(&self) -> String {
        if self.helper.is_some() {
            self.label.clone()
        } else {
            format!("{} (not available on this computer)", self.label)
        }
    }
}

static RENDERERS: RwLock<Vec<KitRenderer>> = RwLock::new(Vec::new());

/// Replace the table of kit renderers.
pub fn set_kit_renderers(renderers: Vec<KitRenderer>) {
    *RENDERERS.write().unwrap_or_else(|e| e.into_inner()) = renderers;
}

/// The kit renderers now in the table.
pub fn kit_renderers() -> Vec<KitRenderer> {
    RENDERERS.read().unwrap_or_else(|e| e.into_inner()).clone()
}

/// The kit renderer with full id `id`, if a kit that's on has it.
pub fn renderer(id: &str) -> Option<KitRenderer> {
    RENDERERS
        .read()
        .unwrap_or_else(|e| e.into_inner())
        .iter()
        .find(|r| r.id == id)
        .cloned()
}

/// Whether `id` is a built-in renderer.
pub fn is_built_in(id: &str) -> bool {
    BUILT_IN.iter().any(|(b, _)| *b == id)
}

/// A renderer's label: the built-in's or the kit's, else the id itself.
pub fn label_of(id: &str) -> String {
    if let Some((_, label)) = BUILT_IN.iter().find(|(b, _)| *b == id) {
        return (*label).into();
    }
    renderer(id).map_or_else(|| id.to_owned(), |r| r.label)
}

/// One entry of the Renderer choice.
#[derive(Clone, Debug, PartialEq)]
pub struct Choice {
    pub id: String,
    pub label: String,
    /// The kit it comes from; `None` for built-ins and missing ones.
    pub kit: Option<String>,
    /// Render can run it on this computer.
    pub available: bool,
    /// What it makes.
    pub outputs: Vec<String>,
    /// The scene names it but no kit that's on has it (shown red, UIC-221).
    pub missing: bool,
}

/// The Renderer choice's entries: built-ins, then the kits' renderers in
/// table order, then `current` marked missing if it is neither.
pub fn choices(current: &str) -> Vec<Choice> {
    let mut out: Vec<Choice> = BUILT_IN
        .iter()
        .map(|(id, label)| Choice {
            id: (*id).into(),
            label: (*label).into(),
            kit: None,
            available: true,
            outputs: crate::render_snapshot::OUTPUT_NAMES
                .iter()
                .map(|s| (*s).to_owned())
                .collect(),
            missing: false,
        })
        .collect();
    out.extend(kit_renderers().into_iter().map(|r| Choice {
        label: r.choice_label(),
        available: r.helper.is_some(),
        id: r.id,
        kit: Some(r.kit_id),
        outputs: r.outputs,
        missing: false,
    }));
    if !out.iter().any(|c| c.id == current) {
        out.push(Choice {
            id: current.into(),
            label: format!("{current} (missing)"),
            kit: None,
            available: false,
            outputs: Vec::new(),
            missing: true,
        });
    }
    out
}

/// Whether a scene's renderer can render now; the refusal says why.
pub fn check(id: &str) -> Result<()> {
    if is_built_in(id) {
        return Ok(());
    }
    let Some(r) = renderer(id) else {
        return Err(format!(
            "This scene renders with {id}, from a kit that isn't installed or is turned off. Turn the kit on, or pick another renderer."
        ));
    };
    if r.helper.is_none() {
        return Err(format!("{} has no helper for {}", r.label, this_platform()));
    }
    Ok(())
}

/// A renderer id a scene may store: a built-in one or `<kit>.<name>`
/// (each part shaped like a kit id). Unknown kits' ids are kept (KIT-1).
pub fn check_id(id: &str) -> Result<()> {
    if is_built_in(id) {
        return Ok(());
    }
    let shaped = |s: &str| {
        !s.is_empty()
            && s.len() <= 32
            && s.starts_with(|c: char| c.is_ascii_lowercase())
            && s.chars()
                .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_')
    };
    match id.split_once('.') {
        Some((kit, name)) if shaped(kit) && shaped(name) => Ok(()),
        _ => Err(format!(
            "Renderer \"{id}\" isn't a renderer id: use {} or <kit id>.<renderer name>",
            BUILT_IN.map(|(b, _)| b).join(", ")
        )),
    }
}

/// What loading the kits' renderers found.
#[derive(Debug, Default)]
pub struct LoadReport {
    pub renderers: Vec<KitRenderer>,
    /// One line per renderer left out or not runnable here.
    pub problems: Vec<String>,
}

/// The renderers of every kit in `kits` that `state` has on. `cache_root`
/// holds each kit's cache folder (`<cache_root>/<kit id>`). Doesn't touch
/// the table: pass the result to [`set_kit_renderers`].
pub fn load(kits: &[FoundKit], state: &KitState, cache_root: &Path) -> LoadReport {
    let platform = this_platform();
    let mut report = LoadReport::default();
    for found in kits {
        let id = found.id();
        if !state.enabled.contains(&id) {
            continue;
        }
        // A broken manifest is already reported by the importers' load.
        let Ok(manifest) = &found.manifest else {
            continue;
        };
        for decl in &manifest.renderers {
            let full = format!("{id}.{}", decl.name);
            let helper = match decl.helper_for(&platform) {
                None => None,
                Some(rel) => {
                    let path = found.dir.join(rel);
                    if path.is_file() {
                        Some(path)
                    } else {
                        report
                            .problems
                            .push(format!("Kit {id}: helper {rel} is missing"));
                        None
                    }
                }
            };
            report.renderers.push(KitRenderer {
                id: full,
                kit_id: id.clone(),
                kit_name: manifest.kit.name.clone(),
                kit_dir: found.dir.clone(),
                label: decl.label.clone(),
                outputs: decl.output_names(),
                helper,
                timeout: Duration::from_secs(decl.timeout_seconds),
                cancel_grace: Duration::from_secs(decl.cancel_grace_seconds),
                cache_dir: cache_root.join(&id),
            });
        }
    }
    report
}

/// A line a helper printed that Operandi reads.
#[derive(Clone, Debug, PartialEq)]
pub enum HelperLine {
    /// `note: <text>`: shown with the render's notes.
    Note(String),
    /// `progress: <0..1>`.
    Progress(f32),
    /// `status: <text>`: the render window's status line.
    Status(String),
    /// `picture: <output name>`: that output is written and complete.
    Picture(String),
}

/// Read one stdout line; `None` for lines Operandi ignores.
pub fn parse_line(line: &str) -> Option<HelperLine> {
    let (key, rest) = line.split_once(':')?;
    let rest = rest.trim();
    match key.trim() {
        "note" if !rest.is_empty() => Some(HelperLine::Note(rest.into())),
        "progress" => rest
            .parse::<f32>()
            .ok()
            .filter(|p| p.is_finite())
            .map(|p| HelperLine::Progress(p.clamp(0.0, 1.0))),
        "status" => Some(HelperLine::Status(rest.into())),
        "picture" if !rest.is_empty() => Some(HelperLine::Picture(rest.into())),
        _ => None,
    }
}

/// What a finished helper run left.
#[derive(Clone, Debug, PartialEq)]
pub struct FrameRun {
    /// The `combined` picture (`.exr` or `.png`).
    pub combined: PathBuf,
    /// The other outputs written: name and file, in the order asked for.
    pub outputs: Vec<(String, PathBuf)>,
    /// Asked-for outputs the helper didn't write.
    pub missing: Vec<String>,
    /// `note:` lines, in order.
    pub notes: Vec<String>,
    /// The render was cancelled; the pictures are what it had by then.
    pub cancelled: bool,
}

/// Most stderr lines shown when a frame fails.
const ERROR_LINES: usize = 5;

/// Run one frame (helper protocol 2): the helper reads `snapshot` and
/// writes into `output` (new and empty), whose `outputs` are those the
/// snapshot asks for. `cancelled` is polled; once it is true the helper
/// gets [`KitRenderer::cancel_grace`] to write what it has and exit after
/// `.cancel` appears, then is stopped. `line` receives each line the
/// helper reports, as it comes.
pub fn run_frame(
    renderer: &KitRenderer,
    snapshot: &Path,
    output: &Path,
    frame: i64,
    outputs: &[String],
    cancelled: &dyn Fn() -> bool,
    line: &mut dyn FnMut(&HelperLine),
) -> Result<FrameRun> {
    let who = &renderer.label;
    let helper = renderer
        .helper
        .as_ref()
        .ok_or_else(|| format!("{who} has no helper for {}", this_platform()))?;
    std::fs::create_dir_all(&renderer.cache_dir).map_err(|e| {
        format!(
            "{who}: can't make its cache folder {}: {e}",
            renderer.cache_dir.display()
        )
    })?;
    let err_log = output.with_extension("stderr.txt");
    let stderr = std::fs::File::create(&err_log).map_err(|e| format!("{who}: can't start: {e}"))?;
    let snapshot = std::path::absolute(snapshot).map_err(|e| e.to_string())?;
    let output_abs = std::path::absolute(output).map_err(|e| e.to_string())?;
    let mut child = Command::new(helper)
        .arg("render")
        .arg(&snapshot)
        .arg(&output_abs)
        .current_dir(&renderer.kit_dir)
        .env("OPERANDI_KIT_PROTOCOL", HELPER_PROTOCOL.to_string())
        .env("OPERANDI_KIT_DIR", &renderer.kit_dir)
        .env("OPERANDI_RENDER_FRAME", frame.to_string())
        .env("OPERANDI_KIT_CACHE", &renderer.cache_dir)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(stderr)
        .spawn()
        .map_err(|e| format!("{who}: can't start its helper program: {e}"))?;
    // Stdout lines come over a channel, so a quiet helper never blocks the
    // cancel and time-limit checks.
    let (tx, rx) = std::sync::mpsc::channel::<String>();
    if let Some(out) = child.stdout.take() {
        std::thread::spawn(move || {
            for l in std::io::BufReader::new(out).lines().map_while(|l| l.ok()) {
                if tx.send(l).is_err() {
                    break;
                }
            }
        });
    }
    let mut notes = Vec::new();
    let mut take_lines = |notes: &mut Vec<String>| {
        while let Ok(text) = rx.try_recv() {
            if let Some(l) = parse_line(&text) {
                if let HelperLine::Note(n) = &l {
                    notes.push(n.clone());
                }
                line(&l);
            }
        }
    };
    let started = Instant::now();
    let mut cancel_at: Option<Instant> = None;
    let status = loop {
        take_lines(&mut notes);
        if let Some(status) = child.try_wait().map_err(|e| e.to_string())? {
            break Some(status);
        }
        if cancel_at.is_none() && cancelled() {
            let _ = std::fs::write(output.join(CANCEL_FILE), b"");
            cancel_at = Some(Instant::now());
        }
        if let Some(at) = cancel_at
            && at.elapsed() >= renderer.cancel_grace
        {
            let _ = child.kill();
            let _ = child.wait();
            break None;
        }
        if cancel_at.is_none() && started.elapsed() >= renderer.timeout {
            let _ = child.kill();
            let _ = child.wait();
            let _ = std::fs::remove_file(&err_log);
            return Err(format!(
                "{who}: the frame took longer than {} s and was stopped",
                renderer.timeout.as_secs()
            ));
        }
        std::thread::sleep(Duration::from_millis(15));
    };
    // The last lines, printed just before the helper exited.
    std::thread::sleep(Duration::from_millis(5));
    take_lines(&mut notes);
    let stderr = std::fs::read_to_string(&err_log).unwrap_or_default();
    let _ = std::fs::remove_file(&err_log);
    let cancelled = cancel_at.is_some();
    let combined = ["combined.exr", "combined.png"]
        .iter()
        .map(|f| output.join(f))
        .find(|p| p.is_file());
    let failed = match status {
        Some(s) if !s.success() => Some(
            s.code()
                .map_or_else(|| "it crashed".to_owned(), |c| format!("exit code {c}")),
        ),
        _ => None,
    };
    if let Some(code) = failed.filter(|_| !cancelled) {
        let lines: Vec<&str> = stderr.lines().filter(|l| !l.trim().is_empty()).collect();
        let tail = lines[lines.len().saturating_sub(ERROR_LINES)..].join("\n");
        return Err(if tail.is_empty() {
            format!("{who}: the helper failed ({code})")
        } else {
            format!("{who}: the helper failed ({code}):\n{tail}")
        });
    }
    let Some(combined) = combined else {
        return Err(if cancelled {
            format!("{who}: cancelled before anything was rendered")
        } else {
            format!("{who}: the helper finished but wrote no combined picture")
        });
    };
    let mut written = Vec::new();
    let mut missing = Vec::new();
    for name in outputs.iter().filter(|n| *n != "combined") {
        let file = output.join(format!("{name}.exr"));
        if file.is_file() {
            written.push((name.clone(), file));
        } else {
            missing.push(name.clone());
        }
    }
    Ok(FrameRun {
        combined,
        outputs: written,
        missing,
        notes,
        cancelled,
    })
}

/// Keep the snapshot and output folders after a render (`KEEP_ENV`).
pub fn keep_folders() -> bool {
    std::env::var(KEEP_ENV).is_ok_and(|v| v == "1")
}

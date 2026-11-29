//! VDB Volume voxels read in the background (volume.rs, volume_bricks.rs):
//! one entry per file and read settings, shared by every item and view
//! that shows it. Reading a big cache takes a second or more, so it runs
//! on its own thread and the viewport draws the volume's box until the
//! bricks are ready; an error is kept so it is shown once, not retried
//! every frame. Each deformed item's field (volume_deform_cache.rs) is
//! kept here too, so one poll collects both.
use operandi_core::volume::VolumeSource;
use operandi_core::volume_bricks::{Bricks, LoadOptions};
use std::collections::BTreeMap;
use std::sync::{Arc, mpsc};

/// Volumes kept read but unused before the oldest is let go.
const KEEP_UNUSED: usize = 4;

/// Where one source is.
#[derive(Clone, Debug)]
pub enum VolumeState {
    Loading,
    Ready(Arc<Bricks>),
    Failed(String),
}

struct Entry {
    state: VolumeState,
    pending: Option<mpsc::Receiver<Result<Bricks, String>>>,
    /// The frame it was last asked for (for letting unused ones go).
    used: u64,
}

#[derive(Default)]
pub struct VolumeCache {
    entries: BTreeMap<VolumeSource, Entry>,
    frame: u64,
    /// Deformed items' fields (volume_stack.rs in the core).
    pub deforms: crate::volume_deform_cache::VolumeDeforms,
}

impl VolumeCache {
    /// Start a new frame: collect what finished reading. True when
    /// something did (the views redraw).
    pub fn poll(&mut self) -> bool {
        self.frame += 1;
        let mut changed = self.deforms.poll();
        for entry in self.entries.values_mut() {
            if let Some(rx) = &entry.pending {
                match rx.try_recv() {
                    Ok(result) => {
                        entry.state = match result {
                            Ok(b) => VolumeState::Ready(Arc::new(b)),
                            Err(e) => VolumeState::Failed(e),
                        };
                        entry.pending = None;
                        changed = true;
                    }
                    Err(mpsc::TryRecvError::Empty) => {}
                    Err(mpsc::TryRecvError::Disconnected) => {
                        entry.state = VolumeState::Failed("Reading the file stopped".into());
                        entry.pending = None;
                        changed = true;
                    }
                }
            }
        }
        // Let the oldest unused volumes go (their memory is the point).
        let mut unused: Vec<(u64, VolumeSource)> = self
            .entries
            .iter()
            .filter(|(_, e)| e.used + 1 < self.frame && e.pending.is_none())
            .map(|(k, e)| (e.used, k.clone()))
            .collect();
        if unused.len() > KEEP_UNUSED {
            unused.sort();
            for (_, key) in &unused[..unused.len() - KEEP_UNUSED] {
                self.entries.remove(key);
            }
        }
        changed
    }

    /// Whether a file is still being read (the app keeps repainting).
    pub fn loading(&self) -> bool {
        self.entries.values().any(|e| e.pending.is_some()) || self.deforms.running()
    }

    /// `source`'s state, starting to read it the first time it is asked.
    pub fn get(&mut self, source: &VolumeSource) -> Option<VolumeState> {
        if source.file.trim().is_empty() {
            return None;
        }
        let frame = self.frame;
        let entry = self.entries.entry(source.clone()).or_insert_with(|| {
            let (tx, rx) = mpsc::channel();
            let path = std::path::PathBuf::from(source.file.trim());
            let options = LoadOptions::of(source);
            let spawned = std::thread::Builder::new()
                .name("Operandi VDB read".into())
                .spawn(move || {
                    let _ = tx.send(operandi_core::volume_bricks::load(&path, &options));
                });
            match spawned {
                Ok(_) => Entry {
                    state: VolumeState::Loading,
                    pending: Some(rx),
                    used: frame,
                },
                Err(e) => Entry {
                    state: VolumeState::Failed(format!("Can't start reading: {e}")),
                    pending: None,
                    used: frame,
                },
            }
        });
        entry.used = frame;
        Some(entry.state.clone())
    }

    /// `source`'s state, without starting to read it.
    pub fn peek(&self, source: &VolumeSource) -> Option<&VolumeState> {
        self.entries.get(source).map(|e| &e.state)
    }

    /// Read `source` again (its file changed on disk).
    pub fn reload(&mut self, source: &VolumeSource) {
        self.entries.remove(source);
    }

    /// Read `source` now, on this thread (tests and scripts).
    #[cfg(test)]
    pub fn get_blocking(&mut self, source: &VolumeSource) -> Option<VolumeState> {
        self.get(source)?;
        if let Some(entry) = self.entries.get_mut(source)
            && let Some(rx) = entry.pending.take()
        {
            entry.state = match rx.recv() {
                Ok(Ok(b)) => VolumeState::Ready(Arc::new(b)),
                Ok(Err(e)) => VolumeState::Failed(e),
                Err(_) => VolumeState::Failed("Reading the file stopped".into()),
            };
        }
        self.entries.get(source).map(|e| e.state.clone())
    }
}

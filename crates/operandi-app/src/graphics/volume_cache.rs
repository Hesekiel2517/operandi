//! VDB Volume voxels read in the background (volume.rs, volume_bricks.rs):
//! one entry per file and read settings, shared by every item and view
//! that shows it. Reading a big cache takes a second or more, so it runs
//! on its own thread and the viewport draws the volume's box until the
//! bricks are ready; an error is kept so it is shown once, not retried
//! every frame.
use operandi_core::volume::VolumeSource;
use operandi_core::volume_bricks::{Bricks, LoadOptions};
use std::collections::BTreeMap;
use std::sync::{Arc, mpsc};

/// Volumes kept read but unused before the oldest is let go.
const KEEP_UNUSED: usize = 4;

/// Files read at once. A sequence playing faster than its files read asks
/// for a new file every frame; the frames past this wait (the item keeps
/// showing the last file it drew) instead of piling up reads.
const MAX_READING: usize = 2;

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
    /// Per item, the voxels it drew last, shown while its next file (a
    /// sequence's next frame) is still being read, so it doesn't blink.
    shown: std::collections::HashMap<u64, Arc<Bricks>>,
}

impl VolumeCache {
    /// Start a new frame: collect what finished reading. True when
    /// something did (the views redraw).
    pub fn poll(&mut self) -> bool {
        self.frame += 1;
        let mut changed = false;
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
        self.entries.values().any(|e| e.pending.is_some())
    }

    /// `source`'s state, starting to read it the first time it is asked.
    pub fn get(&mut self, source: &VolumeSource) -> Option<VolumeState> {
        if source.file.trim().is_empty() {
            return None;
        }
        let frame = self.frame;
        if !self.entries.contains_key(source)
            && self
                .entries
                .values()
                .filter(|e| e.pending.is_some())
                .count()
                >= MAX_READING
        {
            return Some(VolumeState::Loading);
        }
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

    /// What item `item` should draw for `source`: its voxels when read,
    /// else what the item drew last (while the next file reads; a file
    /// that failed shows nothing).
    pub fn shown(&mut self, item: u64, source: &VolumeSource) -> Option<Arc<Bricks>> {
        match self.get(source) {
            Some(VolumeState::Ready(b)) => {
                self.shown.insert(item, b.clone());
                Some(b)
            }
            Some(VolumeState::Loading) => self.shown.get(&item).cloned(),
            _ => {
                self.shown.remove(&item);
                None
            }
        }
    }

    /// Forget what items no longer in the scene drew.
    pub fn keep_shown(&mut self, items: &std::collections::HashSet<u64>) {
        self.shown.retain(|id, _| items.contains(id));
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

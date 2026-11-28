//! VDB sequences: a cache written one file per frame (`smoke.0001.vdb`,
//! `smoke.0002.vdb` ...). Picking any one file of it finds the others in
//! its folder, and the volume then shows the file for the scene's current
//! frame. Frames before the first file and after the last hold the first
//! and last file.
//!
//! Provisional (VDB-Q1): the frame number is the last run of digits in the
//! file's name; a frame with no file of its own shows the nearest one
//! before it.
use crate::volume::Volume;
use serde::{Deserialize, Serialize};
use std::path::Path;

/// Most files one sequence may hold (a folder listing guard).
const MAX_FILES: usize = 100_000;

/// The numbered files a volume plays, found when its file was picked.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Sequence {
    /// The lowest and highest frame numbers found.
    pub first: i64,
    pub last: i64,
    /// Digits in each file's number (0: not zero-padded).
    pub padding: u32,
    /// Added to the scene's frame before the file is looked up: 10 shows
    /// file 11 at frame 1.
    pub offset: i64,
    /// Frame numbers that have a file, when some between first and last
    /// are missing (empty: all are there).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub numbers: Vec<i64>,
}

/// A file name cut round its frame number: folder and name up to the
/// number, the number's digits, and the rest (`.vdb`).
pub fn split_number(file: &str) -> Option<(&str, &str, &str)> {
    let name_start = file.rfind(['/', '\\']).map_or(0, |i| i + 1);
    let name = &file[name_start..];
    let stem_end = name.rfind('.').unwrap_or(name.len());
    let stem = &name[..stem_end];
    let end = stem.rfind(|c: char| c.is_ascii_digit())? + 1;
    let start = stem[..end]
        .rfind(|c: char| !c.is_ascii_digit())
        .map_or(0, |i| i + 1);
    let (a, b) = (name_start + start, name_start + end);
    Some((&file[..a], &file[a..b], &file[b..]))
}

/// The sequence `file` belongs to: the files in its folder that differ
/// from it only in their number. None when it has no number or stands
/// alone.
pub fn detect(file: &str) -> Option<Sequence> {
    let (head, digits, tail) = split_number(file)?;
    let folder = Path::new(file)
        .parent()
        .filter(|p| !p.as_os_str().is_empty());
    let folder = folder.unwrap_or(Path::new("."));
    let prefix = &head[head.rfind(['/', '\\']).map_or(0, |i| i + 1)..];
    let mut found: Vec<(i64, usize)> = Vec::new();
    for entry in std::fs::read_dir(folder).ok()?.flatten().take(MAX_FILES) {
        let name = entry.file_name();
        let Some(name) = name.to_str() else { continue };
        let Some(rest) = name.strip_prefix(prefix) else {
            continue;
        };
        let Some(number) = rest.strip_suffix(tail) else {
            continue;
        };
        if number.is_empty() || !number.bytes().all(|b| b.is_ascii_digit()) {
            continue;
        }
        if let Ok(n) = number.parse::<i64>() {
            found.push((n, number.len()));
        }
    }
    found.sort();
    found.dedup_by_key(|f| f.0);
    if found.len() < 2 {
        return None;
    }
    // Padded when the picked number has a leading zero, or every number
    // has the same width.
    let padded = digits.starts_with('0') && digits.len() > 1
        || found.iter().all(|&(_, w)| w == digits.len());
    let first = found[0].0;
    let last = found[found.len() - 1].0;
    let complete = (last - first + 1) as usize == found.len();
    Some(Sequence {
        first,
        last,
        padding: if padded { digits.len() as u32 } else { 0 },
        offset: 0,
        numbers: if complete {
            Vec::new()
        } else {
            found.iter().map(|f| f.0).collect()
        },
    })
}

impl Sequence {
    /// The frame number shown at scene frame `frame`: held at the ends, a
    /// missing number shows the one before it.
    pub fn number_at(&self, frame: i64) -> i64 {
        let n = frame
            .saturating_add(self.offset)
            .clamp(self.first, self.last);
        if self.numbers.is_empty() {
            return n;
        }
        match self.numbers.binary_search(&n) {
            Ok(i) => self.numbers[i],
            Err(0) => self.numbers[0],
            Err(i) => self.numbers[i - 1],
        }
    }

    /// How many files it has.
    pub fn len(&self) -> usize {
        if self.numbers.is_empty() {
            (self.last - self.first + 1).max(0) as usize
        } else {
            self.numbers.len()
        }
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
}

impl Volume {
    /// The file shown at scene frame `frame`: the picked one, or for a
    /// sequence the one numbered for that frame.
    pub fn file_at(&self, frame: i64) -> String {
        let Some(seq) = &self.sequence else {
            return self.file.clone();
        };
        let Some((head, _, tail)) = split_number(&self.file) else {
            return self.file.clone();
        };
        let n = seq.number_at(frame);
        let width = seq.padding as usize;
        format!("{head}{n:0width$}{tail}")
    }

    /// `source_key` for the file shown at `frame`.
    pub fn source_key_at(&self, frame: i64) -> crate::volume::VolumeSource {
        let mut key = self.source_key();
        key.file = self.file_at(frame);
        key
    }
}

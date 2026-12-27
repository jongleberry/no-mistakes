//! A projected report may reject a bundle that a sibling still needs.
//! Keep only its prefix until a report actually asks for the full payload.
use super::policy::{packed, SAMPLE};
use super::{once_lock_slot, SourceStore};
use dashmap::DashMap;
use std::fs::File;
use std::io::{self, Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::sync::{Arc, OnceLock};

type Prefix = Result<Vec<u8>, Arc<io::Error>>;
pub(super) type Samples = DashMap<PathBuf, Arc<OnceLock<Prefix>>>;

impl SourceStore {
    pub(super) fn packed_sample(&self, path: &Path) -> Result<bool, Arc<io::Error>> {
        // An earlier unrestricted projection may already have loaded the file.
        // In that case projected_read checks the shared bytes directly.
        let cached = match self.inventory.id_for_normalized_path(path) {
            Some(id) => self.reads[id.index()].get().is_some(),
            None => self
                .supplemental_reads
                .get(path)
                .is_some_and(|slot| slot.get().is_some()),
        };
        if cached {
            return Ok(false);
        }
        let samples = self.samples.get_or_init(Default::default);
        let slot = once_lock_slot(samples, path.to_owned());
        let prefix = slot.get_or_init(|| sample(path).map_err(Arc::new));
        prefix
            .as_ref()
            .map(|bytes| packed(bytes))
            .map_err(Arc::clone)
    }

    // Only the unlimited backing store has samples. Never hold open file
    // descriptors for rejected inputs, or re-read their first 8 KiB.
    pub(super) fn resume_sample(&self, path: &Path) -> Option<io::Result<Vec<u8>>> {
        let (_, slot) = self.samples.get()?.remove(path)?;
        let mut bytes = slot.get()?.as_ref().ok()?.clone();
        Some((|| {
            if bytes.len() == SAMPLE {
                let mut file = File::open(path)?;
                file.seek(SeekFrom::Start(SAMPLE as u64))?;
                file.read_to_end(&mut bytes)?;
            }
            Ok(bytes)
        })())
    }
}

fn sample(path: &Path) -> io::Result<Vec<u8>> {
    let mut bytes = Vec::new();
    File::open(path)?
        .take(SAMPLE as u64)
        .read_to_end(&mut bytes)?;
    Ok(bytes)
}

#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
#[path = "samples_tests.rs"]
mod tests;

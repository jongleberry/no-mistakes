use crate::fx::FxHashMap;

#[derive(Default)]
pub(super) struct Names(FxHashMap<String, Read>);

#[derive(Default)]
struct Read {
    external: bool,
    direct_readers: u8,
}

impl Names {
    pub(super) fn externally_read(&self, name: &str) -> bool {
        self.0.get(name).is_some_and(|read| read.external)
    }

    // The caller deduplicates checked files and visits each exact path once per reader.
    // Two readers suffice: at every reachable module at least one is external.
    // A member suffix changes which re-exports we follow, so it never counts here.
    pub(super) fn should_follow(&mut self, name: &str, direct: bool, external: bool) -> bool {
        let read = self.0.entry(name.to_owned()).or_default();
        read.external |= external;
        if !direct {
            return true;
        }
        if read.direct_readers == 2 {
            return false;
        }
        read.direct_readers += 1;
        true
    }
}

#[cfg(all(test, any(nm_shard_all, nm_shard_1)))]
pub(super) mod tests;

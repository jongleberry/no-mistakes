//! Per-profile file maps. One executor profile covers thousands of files, so
//! its options are stored once instead of once per file.
use super::EmbeddedSqlOptions;
use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
};

#[derive(Clone)]
pub struct ProfileMap<T>(BTreeMap<EmbeddedSqlOptions, BTreeMap<PathBuf, T>>);

impl<T> Default for ProfileMap<T> {
    fn default() -> Self {
        Self(BTreeMap::new())
    }
}

impl<T> ProfileMap<T> {
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    pub fn get(&self, path: &Path, profile: &EmbeddedSqlOptions) -> Option<&T> {
        self.0.get(profile)?.get(path)
    }

    pub fn insert(&mut self, path: &Path, profile: &EmbeddedSqlOptions, value: T) {
        if !self.0.contains_key(profile) {
            self.0.insert(profile.clone(), BTreeMap::new());
        }
        let files = self.0.get_mut(profile).expect("profile was just inserted");
        files.insert(path.to_path_buf(), value);
    }

    pub(super) fn extend(&mut self, other: Self) {
        for (profile, files) in other.0 {
            self.0.entry(profile).or_default().extend(files);
        }
    }
}

#[cfg(test)]
mod tests;

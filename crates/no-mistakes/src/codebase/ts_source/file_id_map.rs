use super::FileInventory;
use crate::fx::{fx_map, FxHashMap};
use std::path::{Path, PathBuf};
use std::sync::Arc;

/// Path-addressed storage interned by a frozen [`FileInventory`].
///
/// Hot lookups go through FileId slots. Paths that are not in the inventory
/// (tests and late inserts) land in a small overflow map.
#[derive(Clone)]
pub struct FileIdMap<T> {
    inventory: Arc<FileInventory>,
    first: usize,
    slots: Vec<Option<T>>,
    overflow: FxHashMap<PathBuf, T>,
}

impl<T> Default for FileIdMap<T> {
    fn default() -> Self {
        Self::with_inventory(Arc::new(FileInventory::from_lookup_paths(
            std::iter::empty::<PathBuf>(),
        )))
    }
}

impl<T> FileIdMap<T> {
    #[doc(hidden)]
    pub fn with_inventory(inventory: Arc<FileInventory>) -> Self {
        Self {
            inventory,
            first: 0,
            slots: Vec::new(),
            overflow: fx_map(),
        }
    }

    #[doc(hidden)]
    pub fn from_iter_with_inventory(
        entries: impl IntoIterator<Item = (PathBuf, T)>,
        inventory: Arc<FileInventory>,
    ) -> Self {
        let mut map = Self::with_inventory(inventory);
        for (path, value) in entries {
            map.insert(path, value);
        }
        map
    }

    #[doc(hidden)]
    pub fn from_entries(entries: impl IntoIterator<Item = (PathBuf, T)>) -> Self {
        let entries: Vec<_> = entries.into_iter().collect();
        let inventory = Arc::new(FileInventory::from_lookup_paths(
            entries.iter().map(|(path, _)| path.clone()),
        ));
        Self::from_iter_with_inventory(entries, inventory)
    }

    fn relative_index(&self, path: &Path) -> Option<usize> {
        self.slot_index(path)?.checked_sub(self.first)
    }

    fn slot_index(&self, path: &Path) -> Option<usize> {
        let id = self.inventory.id_for_path(path)?;
        // Inventory lookup may collapse equivalent spellings. Map keys stay
        // the stored inventory path so alias PathBufs do not appear present.
        (self.inventory.path(id)? == path).then_some(id.index())
    }

    pub fn get(&self, path: &Path) -> Option<&T> {
        if let Some(index) = self.relative_index(path) {
            if let Some(value) = self.slots.get(index).and_then(Option::as_ref) {
                return Some(value);
            }
        }
        self.overflow.get(path)
    }

    #[doc(hidden)]
    pub fn get_mut(&mut self, path: &Path) -> Option<&mut T> {
        if let Some(index) = self.relative_index(path) {
            if let Some(value) = self.slots.get_mut(index).and_then(Option::as_mut) {
                return Some(value);
            }
        }
        self.overflow.get_mut(path)
    }

    #[doc(hidden)]
    pub fn insert(&mut self, path: PathBuf, value: T) -> Option<T> {
        self.insert_inner(path, value)
    }

    fn insert_inner(&mut self, path: PathBuf, value: T) -> Option<T> {
        if let Some(index) = self.slot_index(&path) {
            // One-file checks share the repository inventory. Only pay for
            // dense slots when a second distinct inventory key arrives.
            if self.slots.is_empty() {
                self.first = index;
                self.slots.push(None);
            } else if self.slots.len() == 1 && self.first != index {
                self.slots.resize_with(self.inventory.len(), || None);
                self.slots.swap(0, self.first);
                self.first = 0;
            }
            let previous = self.slots[index - self.first].replace(value);
            return previous.or_else(|| self.overflow.remove(&path));
        }
        self.overflow.insert(path, value)
    }

    #[doc(hidden)]
    pub fn remove(&mut self, path: &Path) -> Option<T> {
        self.remove_inner(path)
    }

    fn remove_inner(&mut self, path: &Path) -> Option<T> {
        if let Some(index) = self.relative_index(path) {
            let previous = self.slots.get_mut(index).and_then(Option::take);
            return previous.or_else(|| self.overflow.remove(path));
        }
        self.overflow.remove(path)
    }

    #[doc(hidden)]
    pub fn contains_key(&self, path: &Path) -> bool {
        self.get(path).is_some()
    }

    #[doc(hidden)]
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    #[doc(hidden)]
    pub fn len(&self) -> usize {
        self.slots.iter().filter(|slot| slot.is_some()).count() + self.overflow.len()
    }

    pub fn keys(&self) -> impl Iterator<Item = &PathBuf> {
        self.inventory.as_paths()[self.first..]
            .iter()
            .zip(self.slots.iter())
            .filter_map(|(path, slot)| slot.as_ref().map(|_| path))
            .chain(self.overflow.keys())
    }

    pub fn iter(&self) -> FileIdMapIter<'_, T> {
        self.into_iter()
    }

    pub(crate) fn values_mut(&mut self) -> impl Iterator<Item = &mut T> {
        self.slots
            .iter_mut()
            .flatten()
            .chain(self.overflow.values_mut())
    }

    #[doc(hidden)]
    pub fn values(&self) -> impl Iterator<Item = &T> {
        self.slots
            .iter()
            .filter_map(Option::as_ref)
            .chain(self.overflow.values())
    }

    pub(crate) fn extend(&mut self, other: Self) {
        for (path, value) in other {
            self.insert(path, value);
        }
    }

    pub(crate) fn map_values<U>(self, mut map: impl FnMut(T) -> U) -> FileIdMap<U> {
        // In-place collect can retain the full CheckFileFacts allocation
        // after each slot has been reduced to an Arc. Size the buffer for U.
        let mut slots = Vec::with_capacity(self.slots.len());
        slots.extend(self.slots.into_iter().map(|slot| slot.map(&mut map)));
        FileIdMap {
            inventory: self.inventory,
            first: self.first,
            slots,
            overflow: self
                .overflow
                .into_iter()
                .map(|(path, value)| (path, map(value)))
                .collect(),
        }
    }
}

#[path = "file_id_map_iter.rs"]
mod iter;
pub use iter::{FileIdMapIter, FileIdMapIterMut};

#[cfg(all(test, any(nm_shard_all, nm_shard_1)))]
mod tests;

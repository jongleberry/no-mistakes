use rustc_hash::FxHashMap;

#[derive(Default)]
pub(super) struct FunctionIndex<'a> {
    active: FxHashMap<&'a str, usize>,
    saved: Vec<FxHashMap<&'a str, Option<usize>>>,
}

impl<'a> FunctionIndex<'a> {
    pub(super) fn open(&mut self) {
        self.saved.push(FxHashMap::default());
    }

    pub(super) fn close(&mut self) -> bool {
        let Some(saved) = self.saved.pop() else {
            return false;
        };
        let changed = !saved.is_empty();
        for (name, index) in saved {
            self.replace(name, index);
        }
        changed
    }

    pub(super) fn is_global(&self) -> bool {
        self.saved.is_empty()
    }

    pub(super) fn define(&mut self, name: &'a str, index: Option<usize>) {
        let previous = self.replace(name, index);
        if let Some(saved) = self.saved.last_mut() {
            saved.entry(name).or_insert(previous);
        }
    }

    pub(super) fn get(&self, name: &str) -> Option<usize> {
        self.active.get(name).copied()
    }

    fn replace(&mut self, name: &'a str, index: Option<usize>) -> Option<usize> {
        if let Some(index) = index {
            self.active.insert(name, index)
        } else {
            self.active.remove(name)
        }
    }
}

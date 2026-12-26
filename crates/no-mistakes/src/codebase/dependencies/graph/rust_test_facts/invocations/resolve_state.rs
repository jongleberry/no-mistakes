use super::types::RustUseBinding;

#[derive(Default)]
pub(super) struct ResolveState {
    active_uses: Vec<*const RustUseBinding>,
    /// Globs already read for a name in the current query. Reading one again
    /// adds nothing, and it would repeat work for globs that share a target.
    seen_globs: Vec<(*const RustUseBinding, String)>,
    /// Read a glob without a known target as one that lacks the name.
    pub(super) assume_unrelated: bool,
}

impl ResolveState {
    /// The state to resolve the path of a glob, which cannot start at a name
    /// that the glob itself brings in.
    pub(super) fn for_glob(binding: &RustUseBinding, assume_unrelated: bool) -> Self {
        Self {
            active_uses: vec![std::ptr::from_ref(binding)],
            assume_unrelated,
            ..Self::default()
        }
    }

    pub(super) fn is_active(&self, binding: &RustUseBinding) -> bool {
        self.active_uses.contains(&std::ptr::from_ref(binding))
    }

    pub(super) fn enter_use(&mut self, binding: &RustUseBinding) -> bool {
        let key = std::ptr::from_ref(binding);
        if self.active_uses.contains(&key) {
            return false;
        }
        self.active_uses.push(key);
        true
    }

    pub(super) fn exit_use(&mut self, binding: &RustUseBinding) {
        let key = std::ptr::from_ref(binding);
        if let Some(index) = self.active_uses.iter().rposition(|active| *active == key) {
            self.active_uses.remove(index);
        }
    }

    /// Run one glob query with its own set of globs already read.
    pub(super) fn glob_query<T>(&mut self, query: impl FnOnce(&mut Self) -> T) -> T {
        let outer = std::mem::take(&mut self.seen_globs);
        let result = query(self);
        self.seen_globs = outer;
        result
    }

    /// Run one alternative branch inheriting ancestor reads without sharing
    /// reads recorded inside this branch with sibling alternatives.
    pub(super) fn glob_branch<T>(&mut self, query: impl FnOnce(&mut Self) -> T) -> T {
        let saved = self.seen_globs.clone();
        let result = query(self);
        self.seen_globs = saved;
        result
    }

    pub(super) fn first_read(&mut self, binding: &RustUseBinding, name: &str) -> bool {
        let key = (std::ptr::from_ref(binding), name.to_string());
        if self.seen_globs.contains(&key) {
            return false;
        }
        self.seen_globs.push(key);
        true
    }
}

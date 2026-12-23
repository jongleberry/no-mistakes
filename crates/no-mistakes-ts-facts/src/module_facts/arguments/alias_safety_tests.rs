use crate::fx::FxHashMap;
use oxc_syntax::symbol::SymbolId;

#[derive(Default)]
pub(in super::super) struct AliasSafety {
    pub(super) entries: FxHashMap<SymbolId, bool>,
    pub(in super::super) default_path_members: Option<bool>,
    pub(in super::super) process_cwd_stable: Option<bool>,
    pub(in super::super) global_url: Option<bool>,
    pub(in super::super) module_meta_paths: Option<bool>,
    pub(in super::super) commonjs_paths: Option<bool>,
    pub(in super::super) unknown_origin:
        Option<std::sync::Arc<crate::module_facts::arguments::PathOrigin>>,
    pub(super) scanned_references: usize,
}

impl AliasSafety {
    pub(in super::super) fn cached_bindings(&self) -> usize {
        self.entries.len()
    }
}

macro_rules! record_reference_scan {
    ($cache:expr) => {
        $cache.scanned_references += 1;
    };
}

use super::Vals;
use crate::fx::{FxHashMap, FxHashSet};
use std::cell::Cell;

/// Callback invocations one evaluation may make across every nested chain.
pub(super) const MAX_INVOCATIONS: usize = 65_536;

pub struct Ctx<'a> {
    pub(super) vals: &'a Vals,
    pub(super) const_strings: Option<&'a FxHashMap<String, String>>,
    pub(super) const_objects: Option<&'a FxHashMap<String, super::Val>>,
    pub(super) object_shadowed: bool,
    pub(super) functions: Option<&'a super::Functions<'a>>,
    pub(super) import_names: Option<&'a FxHashSet<String>>,
    pub(super) shadowed: Option<&'a dyn Fn(&str) -> bool>,
    pub(super) projections: std::cell::RefCell<Vec<u32>>,
    pub(super) reads: std::cell::RefCell<FxHashMap<u32, String>>,
    pub(super) source: &'a str,
    /// Set when a result may hold an object of its root array.
    pub(super) shared: Cell<bool>,
    /// Set when an object property fell back to `Val::Opaque`.
    pub(super) had_opaque: Cell<bool>,
    /// Invocations left before the evaluation is too large to finish.
    pub(super) budget: Cell<usize>,
}

impl<'a> Ctx<'a> {
    pub fn take_projection_ends(&self) -> Vec<u32> {
        self.projections.take()
    }
    /// Module receivers reached during evaluation, excluding callback bindings.
    pub fn receiver_reads(self) -> impl Iterator<Item = (u32, String)> {
        self.reads.into_inner().into_iter()
    }
    pub fn had_opaque(&self) -> bool {
        self.had_opaque.get()
    }
    pub fn new(vals: &'a Vals, source: &'a str) -> Self {
        Self {
            vals,
            const_strings: None,
            const_objects: None,
            object_shadowed: false,
            functions: None,
            import_names: None,
            shadowed: None,
            projections: Default::default(),
            reads: Default::default(),
            source,
            shared: Default::default(),
            had_opaque: Default::default(),
            budget: Cell::new(MAX_INVOCATIONS),
        }
    }
    pub fn with_const_strings(mut self, const_strings: &'a FxHashMap<String, String>) -> Self {
        self.const_strings = Some(const_strings);
        self
    }
    pub fn with_const_objects(mut self, const_objects: &'a FxHashMap<String, super::Val>) -> Self {
        self.const_objects = Some(const_objects);
        self
    }
    pub fn with_object_shadowed(mut self, shadowed: bool) -> Self {
        self.object_shadowed = shadowed;
        self
    }
    /// Functions callbacks may call. The caller proves that each call in the
    /// chain reaches the function of that name.
    pub fn with_functions(mut self, functions: Option<&'a super::Functions<'a>>) -> Self {
        self.functions = functions;
        self
    }
    pub fn with_import_names(mut self, import_names: &'a FxHashSet<String>) -> Self {
        self.import_names = Some(import_names);
        self
    }
    pub fn with_shadowed(mut self, shadowed: &'a dyn Fn(&str) -> bool) -> Self {
        self.shadowed = Some(shadowed);
        self
    }
    pub(super) fn is_shadowed(&self, name: &str) -> bool {
        self.shadowed.is_some_and(|f| f(name))
    }
    pub(super) fn mark_shared(&self, value: &super::Val) {
        if matches!(value, super::Val::Obj(_) | super::Val::Arr(_)) {
            self.shared.set(true);
        }
    }
}

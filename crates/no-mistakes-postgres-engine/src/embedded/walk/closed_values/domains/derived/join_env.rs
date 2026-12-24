//! What a joined list may read besides its closed arrays.
use super::{Functions, Val};

pub(in crate::embedded::walk) type ConstStrings = crate::fx::FxHashMap<String, String>;
pub(in crate::embedded::walk) type ConstObjects = crate::fx::FxHashMap<String, Val>;

#[derive(Clone, Copy)]
pub(in crate::embedded::walk) struct JoinEnv<'a> {
    pub(in crate::embedded::walk) strings: &'a ConstStrings,
    pub(in crate::embedded::walk) objects: &'a ConstObjects,
    pub(in crate::embedded::walk) object_shadowed: bool,
    pub(in crate::embedded::walk) functions: Option<&'a Functions<'a>>,
}

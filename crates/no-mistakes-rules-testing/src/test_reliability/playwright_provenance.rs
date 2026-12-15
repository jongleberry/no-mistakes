use rustc_hash::FxHashMap;
use std::sync::Arc;

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct ImportRef {
    pub specifier: Arc<str>,
    pub name: Arc<str>,
}

impl ImportRef {
    pub fn new(specifier: &str, name: &str) -> Self {
        Self {
            specifier: Arc::from(specifier),
            name: Arc::from(name),
        }
    }

    pub fn is_playwright_test(&self) -> bool {
        self.specifier.as_ref() == "@playwright/test" && self.name.as_ref() == "test"
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct WrapperCall {
    pub callee: ImportRef,
    pub arg_index: usize,
}

#[derive(Clone, Debug)]
pub struct WrapperSummary {
    pub param_index: usize,
    pub wrappers: Vec<WrapperCall>,
    pub derived_at: Option<u32>,
}

#[derive(Clone, Debug)]
pub struct FixtureInitializer {
    pub import: ImportRef,
    pub wrappers: Vec<WrapperCall>,
    pub derived_at: Option<u32>,
}

#[derive(Default)]
pub struct FixtureInitializers {
    pub values: FxHashMap<String, FixtureInitializer>,
    pub uncertain: FxHashMap<String, (&'static str, Vec<ImportRef>)>,
    pub wrappers: FxHashMap<String, WrapperSummary>,
}

use std::path::PathBuf;

/// A JSX render site before its import is resolved and filtered against a
/// target component.
#[derive(Clone)]
pub struct RawCallsite {
    /// The import specifier the rendered name comes from, or the file's own
    /// path for a component declared in it.
    pub module: PathBuf,
    pub exported_name: String,
    /// The `Card` of `<ui.Card>`, used when `ui` turns out to be a namespace
    /// that the imported module exports by name.
    pub member: Option<String>,
    pub line: usize,
    pub props: Vec<String>,
    pub has_spread: bool,
}

#[derive(Clone)]
pub struct UsageFileFacts {
    /// `(import specifier, exported name)` for each runtime import binding.
    pub imports: Vec<(String, String)>,
    /// Module-scoped wrappers forward exports during the usage query only.
    pub forwards: Vec<crate::codebase::ts_symbols::NamedImport>,
    pub loader_gaps: Vec<LoaderGap>,
    pub callsites: Vec<RawCallsite>,
}

/// Evidence for an uncertain selection, resolved only against the requested target.
#[derive(Clone, Default)]
pub struct LoaderGap {
    pub wrapper: String,
    pub line: usize,
    pub modules: Vec<String>,
    pub locals: Vec<String>,
    pub computed: bool,
    pub fallback: bool,
}

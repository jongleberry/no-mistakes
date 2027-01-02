/// Exact `new URL(..., import.meta.url)` call site superseded by a read alias.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct AliasResourceSite {
    pub source: std::path::PathBuf,
    pub start: u32,
}

/// The literal target before capture expansion, including non-URL aliases.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AliasReplacement {
    pub target: std::path::PathBuf,
    pub site: Option<AliasResourceSite>,
    pub package_like: bool,
}

/// A compiled-ready Jest `moduleNameMapper` entry scoped to one project.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ModuleNameMapping {
    pub pattern: String,
    pub replacements: Vec<String>,
    pub require_from: Option<std::path::PathBuf>,
    pub alias: Option<AliasReplacement>,
}

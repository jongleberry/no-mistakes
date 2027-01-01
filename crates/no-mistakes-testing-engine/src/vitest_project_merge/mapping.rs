/// Exact `new URL(..., import.meta.url)` call site superseded by a read alias.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct AliasResourceSite {
    pub source: std::path::PathBuf,
    pub target: std::path::PathBuf,
    pub line: usize,
}

/// A compiled-ready Jest `moduleNameMapper` entry scoped to one project.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ModuleNameMapping {
    pub pattern: String,
    pub replacements: Vec<String>,
    pub require_from: Option<std::path::PathBuf>,
    pub resource_site: Option<AliasResourceSite>,
}

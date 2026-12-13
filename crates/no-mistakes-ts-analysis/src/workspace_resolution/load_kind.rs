/// Runtime operation that resolves a package specifier. TypeScript resolution
/// remains independent; this selects the workspace fallback's export condition.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum WorkspaceLoadKind {
    Import,
    Require,
}

impl Default for WorkspaceLoadKind {
    fn default() -> Self {
        Self::Import
    }
}

impl From<no_mistakes_ts_facts::extract::ImportKind> for WorkspaceLoadKind {
    fn from(kind: no_mistakes_ts_facts::extract::ImportKind) -> Self {
        match kind {
            no_mistakes_ts_facts::extract::ImportKind::Require
            | no_mistakes_ts_facts::extract::ImportKind::RequireResolve => Self::Require,
            no_mistakes_ts_facts::extract::ImportKind::Static
            | no_mistakes_ts_facts::extract::ImportKind::Type
            | no_mistakes_ts_facts::extract::ImportKind::Dynamic => Self::Import,
        }
    }
}

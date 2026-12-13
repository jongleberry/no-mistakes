/// Module-resolution operation that resolves a package specifier. TypeScript
/// resolution remains independent; this selects the workspace fallback's export
/// conditions.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum WorkspaceLoadKind {
    Import,
    Require,
    Type,
}

impl From<no_mistakes_ts_facts::extract::ImportKind> for WorkspaceLoadKind {
    fn from(kind: no_mistakes_ts_facts::extract::ImportKind) -> Self {
        match kind {
            no_mistakes_ts_facts::extract::ImportKind::Require
            | no_mistakes_ts_facts::extract::ImportKind::RequireResolve => Self::Require,
            no_mistakes_ts_facts::extract::ImportKind::Type => Self::Type,
            no_mistakes_ts_facts::extract::ImportKind::Static
            | no_mistakes_ts_facts::extract::ImportKind::Dynamic => Self::Import,
        }
    }
}

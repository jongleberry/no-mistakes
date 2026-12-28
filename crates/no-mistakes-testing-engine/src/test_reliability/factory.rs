use std::sync::Arc;

/// How a runner consumes a listed module export.
#[derive(Eq, Hash, PartialEq)]
pub struct ConfigExport {
    pub name: Arc<str>,
    pub vitest: bool,
    pub called: bool,
}

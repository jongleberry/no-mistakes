use super::super::{EmbeddedSqlCall, EmbeddedSqlOptions};
use ruff_python_parser::{parse_module, ParseError};
use std::path::Path;

mod calls;
mod expressions;
mod names;
mod statements;
use names::Scope;

pub(super) fn supports(path: &Path, profile: &EmbeddedSqlOptions) -> bool {
    path.extension().is_some_and(|extension| extension == "py")
        && profile.import_specifier == "psycopg"
        && profile.executor_names.iter().any(|name| name == "execute")
}

pub(super) fn extract(source: &str) -> Result<Vec<EmbeddedSqlCall>, ParseError> {
    let module = parse_module(source)?;
    let mut collector = Collector {
        source,
        calls: Vec::new(),
    };
    collector.statements(module.suite(), &mut Scope::new());
    Ok(collector.calls)
}

struct Collector<'a> {
    source: &'a str,
    calls: Vec<EmbeddedSqlCall>,
}

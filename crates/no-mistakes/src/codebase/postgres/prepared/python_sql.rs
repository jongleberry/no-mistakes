use super::super::{EmbeddedSqlCall, EmbeddedSqlOptions};
use ruff_python_parser::{parse_module, ParseError};
use std::{collections::BTreeMap, path::Path};

mod calls;
mod expressions;
mod names;
mod statements;
use names::Scope;

pub(crate) type LiteralTokens = BTreeMap<(u32, u32), String>;

pub(super) fn supports(path: &Path, profile: &EmbeddedSqlOptions) -> bool {
    path.extension().is_some_and(|extension| extension == "py")
        && profile.import_specifier == "psycopg"
        && profile.executor_names.iter().any(|name| name == "execute")
}

pub(crate) fn extract(
    source: &str,
    retain_literals: bool,
) -> Result<(Vec<EmbeddedSqlCall>, LiteralTokens), ParseError> {
    let module = parse_module(source)?;
    let mut collector = Collector {
        source,
        calls: Vec::new(),
        literals: retain_literals.then(LiteralTokens::new),
    };
    collector.statements(module.suite(), &mut Scope::new());
    Ok((collector.calls, collector.literals.unwrap_or_default()))
}

struct Collector<'a> {
    source: &'a str,
    calls: Vec<EmbeddedSqlCall>,
    literals: Option<LiteralTokens>,
}

#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
mod tests;

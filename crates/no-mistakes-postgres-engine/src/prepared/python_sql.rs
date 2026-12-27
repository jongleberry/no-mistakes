use super::super::{EmbeddedSqlCall, EmbeddedSqlOptions};
use ruff_python_parser::{parse_module, ParseError};
use std::{collections::BTreeMap, path::Path};

mod calls;
mod expressions;
mod markers;

pub(super) fn file_parameters(source: &str) -> Option<String> {
    if !source.contains("%s") && !source.contains("%(") && !source.contains("%%") {
        return None;
    }
    let mut sql = super::literal_sql::LiteralSql::new();
    sql.text = source.to_owned();
    markers::translate(&mut sql, Driver::Psycopg2)?;
    Some(sql.text)
}
mod names;
mod statements;
use names::Scope;

pub type LiteralTokens = BTreeMap<(u32, u32), String>;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Driver {
    Psycopg,
    Psycopg2,
}

#[derive(Clone, Debug)]
pub struct PythonSqlCall {
    pub driver: Driver,
    pub call: EmbeddedSqlCall,
}

pub fn driver(profile: &EmbeddedSqlOptions) -> Option<Driver> {
    match profile.import_specifier.as_str() {
        "psycopg" if profile.executor_names.iter().any(|name| name == "execute") => {
            Some(Driver::Psycopg)
        }
        "psycopg2"
            if profile
                .executor_names
                .iter()
                .any(|name| matches!(name.as_str(), "execute" | "executemany")) =>
        {
            Some(Driver::Psycopg2)
        }
        _ => None,
    }
}

pub(super) fn supports(path: &Path, profile: &EmbeddedSqlOptions) -> bool {
    path.extension().is_some_and(|extension| extension == "py") && driver(profile).is_some()
}

pub fn select_calls(calls: &[PythonSqlCall], profile: &EmbeddedSqlOptions) -> Vec<EmbeddedSqlCall> {
    let Some(wanted) = driver(profile) else {
        return Vec::new();
    };
    calls
        .iter()
        .filter(|entry| {
            entry.driver == wanted && profile.executor_names.contains(&entry.call.callee)
        })
        .map(|entry| entry.call.clone())
        .collect()
}

pub fn extract(
    source: &str,
    retain_literals: bool,
) -> Result<(Vec<PythonSqlCall>, LiteralTokens), ParseError> {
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
    calls: Vec<PythonSqlCall>,
    literals: Option<LiteralTokens>,
}

#[cfg(test)]
mod tests;

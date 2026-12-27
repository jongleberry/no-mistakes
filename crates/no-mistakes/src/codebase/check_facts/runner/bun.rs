use crate::codebase::ts_source::SourceStore;
use dashmap::DashMap;
use serde::Deserialize;
use std::path::{Path, PathBuf};

/// Shared by scoped fact views. Only selected configs with inheriting tests need parsing.
#[derive(Default)]
pub(crate) struct PreparedBunConfigs(DashMap<PathBuf, Option<Retry>>);

#[derive(Clone, Copy)]
pub(crate) struct Retry {
    pub line: usize,
    pub count: Result<u64, &'static str>,
}

#[derive(Deserialize)]
struct BunConfig {
    test: Option<Test>,
}

#[derive(Deserialize)]
struct Test {
    retry: Option<toml::Spanned<toml::Value>>,
}

impl PreparedBunConfigs {
    pub(crate) fn retry(&self, path: &Path, sources: &SourceStore) -> Option<Retry> {
        *self
            .0
            .entry(path.to_owned())
            .or_insert_with(|| match sources.read_path(path) {
                Ok(source) => parse(&source),
                Err(_) => Some(Retry {
                    line: 1,
                    count: Err("bunfig.toml could not be read"),
                }),
            })
    }
}

fn line(source: &str, offset: usize) -> usize {
    source.as_bytes()[..offset]
        .iter()
        .filter(|&&b| b == b'\n')
        .count()
        + 1
}

fn parse(source: &str) -> Option<Retry> {
    let config = match toml::from_str::<BunConfig>(source) {
        Ok(config) => config,
        Err(error) => {
            return Some(Retry {
                line: line(source, error.span().map_or(0, |span| span.start)),
                count: Err("bunfig.toml is not a valid Bun configuration"),
            })
        }
    };
    let value = config.test?.retry?;
    // Bun truncates fractional retry counts and makes no retries for negative values.
    let count = match value.get_ref() {
        toml::Value::Integer(n) => Ok((*n).max(0) as u64),
        toml::Value::Float(n) if n.is_finite() => Ok(*n as u64),
        _ => Err("test.retry must be a number"),
    };
    Some(Retry {
        line: line(source, value.span().start),
        count,
    })
}

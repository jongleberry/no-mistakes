use crate::codebase::ts_source::SourceStore;
use dashmap::DashMap;
use serde::Deserialize;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

/// Shared by scoped fact views. Config paths are selected once and only those
/// applicable to inheriting tests are parsed.
#[derive(Default)]
pub(crate) struct PreparedBunConfigs {
    retries: DashMap<PathBuf, Option<Retry>>,
    configs: OnceLock<BTreeMap<PathBuf, PathBuf>>,
}

#[derive(Clone)]
pub(crate) struct Retry {
    pub line: usize,
    pub count: Result<u64, String>,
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
    /// Visible `bunfig.toml` paths by directory, selected once from the
    /// invocation's prepared inventory.
    pub(crate) fn configs(&self, sources: &SourceStore) -> &BTreeMap<PathBuf, PathBuf> {
        self.configs.get_or_init(|| {
            sources
                .inventory()
                .paths()
                .iter()
                .filter(|path| path.file_name().is_some_and(|name| name == "bunfig.toml"))
                .filter_map(|path| Some((path.parent()?.to_owned(), path.clone())))
                .collect()
        })
    }

    pub(crate) fn retry(&self, path: &Path, sources: &SourceStore) -> Option<Retry> {
        self.retries
            .entry(path.to_owned())
            .or_insert_with(|| match sources.read_path(path) {
                Ok(source) => parse(&source),
                Err(error) => Some(Retry {
                    line: 1,
                    count: Err(format!("bunfig.toml could not be read ({error})")),
                }),
            })
            .clone()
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
                count: Err("bunfig.toml is not a valid Bun configuration".into()),
            })
        }
    };
    let value = config.test?.retry?;
    // Bun truncates fractional retry counts and makes no retries for negative values.
    let count = match value.get_ref() {
        toml::Value::Integer(n) => Ok((*n).max(0) as u64),
        toml::Value::Float(n) if n.is_finite() => Ok(*n as u64),
        _ => Err("test.retry must be a number".into()),
    };
    Some(Retry {
        line: line(source, value.span().start),
        count,
    })
}

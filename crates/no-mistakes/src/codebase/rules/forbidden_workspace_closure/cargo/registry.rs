use super::{edges, git, SourceStore};
use anyhow::Result;
use serde::Deserialize;
use std::collections::BTreeMap;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

const CRATES_IO_GIT: &str = "https://github.com/rust-lang/crates.io-index";
const CRATES_IO_SPARSE: &str = "sparse+https://index.crates.io/";

#[derive(Default, Deserialize)]
#[serde(default)]
struct Config {
    registries: BTreeMap<String, RegistryConfig>,
    patch: BTreeMap<String, edges::Specs>,
    include: Vec<toml::Value>,
}

#[derive(Deserialize)]
struct RegistryConfig {
    index: Option<String>,
}

pub(super) type Registries = BTreeMap<String, String>;

#[derive(Default)]
pub(super) struct CargoConfig {
    pub registries: Registries,
    pub patches: BTreeMap<String, edges::Specs>,
}

impl CargoConfig {
    fn merge(&mut self, other: Self) {
        self.registries.extend(other.registries);
        for (upstream, specs) in other.patches {
            merge_patch(&mut self.patches, upstream, specs);
        }
    }
}

pub(super) fn apply_patches(
    mut base: BTreeMap<String, edges::Specs>,
    overlay: BTreeMap<String, edges::Specs>,
) -> BTreeMap<String, edges::Specs> {
    for (upstream, specs) in overlay {
        merge_patch(&mut base, upstream, specs);
    }
    base
}

fn merge_patch(base: &mut BTreeMap<String, edges::Specs>, upstream: String, specs: edges::Specs) {
    let matching = base
        .keys()
        .filter(|existing| same_upstream(existing, &upstream))
        .cloned()
        .collect::<Vec<_>>();
    if matching.is_empty() {
        base.insert(upstream, specs);
    } else {
        for existing in matching {
            base.entry(existing).or_default().extend(specs.clone());
        }
    }
}

fn same_upstream(a: &str, b: &str) -> bool {
    a == b || (is_crates_io(a) && is_crates_io(b)) || git::same_repository(a, b)
}

fn is_crates_io(upstream: &str) -> bool {
    matches!(upstream, "crates-io" | CRATES_IO_GIT | CRATES_IO_SPARSE)
}

pub(super) fn load(root: &Path, workspace: &Path, sources: &SourceStore) -> Result<CargoConfig> {
    load_merged(root, workspace, sources).ok_or_else(|| anyhow::anyhow!("unreadable Cargo config"))
}

fn load_merged(root: &Path, workspace: &Path, sources: &SourceStore) -> Option<CargoConfig> {
    let mut files = Vec::new();
    for dir in workspace.ancestors().take_while(|dir| dir.starts_with(root)) {
        match read(dir, sources) {
            Ok(Some(file)) => files.push(file),
            Ok(None) => {}
            Err(_) => return None,
        }
    }
    let mut merged = CargoConfig::default();
    for (path, config) in files.into_iter().rev() {
        merged.merge(expand(path, config, root, sources, 0)?);
    }
    Some(merged)
}

fn expand(
    path: PathBuf,
    config: Config,
    root: &Path,
    sources: &SourceStore,
    depth: usize,
) -> Option<CargoConfig> {
    if depth >= 8 {
        return None;
    }
    let mut merged = CargoConfig::default();
    for value in &config.include {
        let (include, optional) = include(value)?;
        let include = crate::codebase::ts_resolver::normalize_path(&path.parent()?.join(include));
        if !include.starts_with(root) {
            if optional {
                continue;
            }
            return None;
        }
        match read_exact(&include, sources) {
            Ok(Some(nested)) => {
                merged.merge(expand(include, nested, root, sources, depth + 1)?);
            }
            Ok(None) if optional => {}
            _ => return None,
        }
    }
    merged.merge(inline(config));
    Some(merged)
}

fn include(value: &toml::Value) -> Option<(PathBuf, bool)> {
    match value {
        toml::Value::String(path) => Some((PathBuf::from(path), false)),
        toml::Value::Table(table) => {
            let path = table.get("path")?.as_str()?;
            let optional = table.get("optional").and_then(toml::Value::as_bool).unwrap_or(false);
            Some((PathBuf::from(path), optional))
        }
        _ => None,
    }
}

fn inline(config: Config) -> CargoConfig {
    let registries = config
        .registries
        .into_iter()
        .filter_map(|(name, definition)| definition.index.map(|index| (name, index)))
        .collect();
    CargoConfig {
        registries,
        patches: config.patch,
    }
}

fn read(dir: &Path, sources: &SourceStore) -> anyhow::Result<Option<(PathBuf, Config)>> {
    for name in [".cargo/config", ".cargo/config.toml"] {
        let path = dir.join(name);
        if let Some(config) = read_exact(&path, sources)? {
            return Ok(Some((path, config)));
        }
    }
    Ok(None)
}

fn read_exact(path: &Path, sources: &SourceStore) -> anyhow::Result<Option<Config>> {
    match sources.read_path(path) {
        Ok(text) => Ok(Some(toml::from_str(&text)?)),
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(None),
        Err(error) => Err(anyhow::Error::new(error)),
    }
}

#[derive(Clone, Copy)]
pub(super) enum Registry<'a> {
    CratesIo,
    Named { name: &'a str, index: &'a str },
}

impl<'a> Registry<'a> {
    pub(super) fn resolve(name: Option<&'a str>, registries: &'a Registries) -> Option<Self> {
        match name {
            None | Some("crates-io") => Some(Self::CratesIo),
            Some(name) => Some(Self::Named { name, index: registries.get(name)? }),
        }
    }

    pub(super) fn matches_lock(self, source: &str) -> bool {
        match self {
            Self::CratesIo => source.strip_prefix("registry+") == Some(CRATES_IO_GIT)
                || source == CRATES_IO_SPARSE,
            Self::Named { index, .. } => match index.split_once('+') {
                Some(("sparse", _)) => source == index,
                _ => source.strip_prefix("registry+") == Some(index),
            },
        }
    }

    pub(super) fn matches_patch(self, upstream: &str) -> bool {
        match self {
            Self::CratesIo => matches!(upstream, "crates-io" | CRATES_IO_GIT | CRATES_IO_SPARSE),
            Self::Named { name, index } => upstream == name || upstream == index,
        }
    }
}

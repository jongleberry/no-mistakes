use super::{manifest::Member, SourceStore};
use serde::Deserialize;
use std::collections::BTreeMap;
use std::io::ErrorKind;
use std::path::Path;

const CRATES_IO_GIT: &str = "https://github.com/rust-lang/crates.io-index";
const CRATES_IO_SPARSE: &str = "sparse+https://index.crates.io/";

#[derive(Deserialize)]
struct Config {
    #[serde(default)]
    registries: BTreeMap<String, RegistryConfig>,
    #[serde(default)]
    include: Vec<toml::Value>,
}

#[derive(Deserialize)]
struct RegistryConfig {
    index: Option<String>,
}

pub(super) type Registries = BTreeMap<String, String>;

pub(super) fn load_for<'a>(
    root: &Path,
    workspace: &Path,
    sources: &SourceStore,
    members: impl Iterator<Item = &'a Member>,
) -> Registries {
    let needs_config = members.flat_map(|member| &member.edges).any(|edge| {
        edge.registry.as_deref().is_some_and(|name| name != "crates-io")
    });
    if needs_config {
        load(root, workspace, sources).unwrap_or_default()
    } else {
        Registries::new()
    }
}

fn load(root: &Path, workspace: &Path, sources: &SourceStore) -> Option<Registries> {
    let mut registries = Registries::new();
    for dir in workspace.ancestors().take_while(|dir| dir.starts_with(root)) {
        let Some(config) = read(dir, sources).ok()? else {
            continue;
        };
        for (name, definition) in config.registries {
            if let Some(index) = definition.index {
                registries.entry(name).or_insert(index);
            }
        }
        // Included values outrank ancestors but are below this file's inline
        // values. Stop inheriting when an include could supply the index.
        if !config.include.is_empty() {
            break;
        }
    }
    Some(registries)
}

fn read(dir: &Path, sources: &SourceStore) -> anyhow::Result<Option<Config>> {
    for name in [".cargo/config", ".cargo/config.toml"] {
        match sources.read_path(&dir.join(name)) {
            Ok(text) => return Ok(Some(toml::from_str(&text)?)),
            Err(error) if error.kind() == ErrorKind::NotFound => {}
            Err(error) => return Err(anyhow::Error::new(error)),
        }
    }
    Ok(None)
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

use super::{CargoConfig, SourceStore};
use anyhow::{anyhow, Result};
use serde::Deserialize;
use std::collections::BTreeMap;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

#[derive(Default, Deserialize)]
#[serde(default)]
struct Config {
    registries: BTreeMap<String, RegistryConfig>,
    patch: toml::Table,
    include: Vec<Include>,
}

#[derive(Deserialize)]
#[serde(untagged)]
enum Include {
    Required(PathBuf),
    Detailed {
        path: PathBuf,
        #[serde(default)]
        optional: bool,
    },
}

#[derive(Deserialize)]
struct RegistryConfig {
    index: Option<String>,
}

#[derive(Default)]
struct Layers {
    known: CargoConfig,
    patch: toml::Table,
}

pub(in super::super) fn load(
    root: &Path,
    workspace: &Path,
    sources: &SourceStore,
) -> Result<CargoConfig> {
    match load_merged(root, workspace, sources) {
        Ok(config) => Ok(config),
        Err(error) if error.is::<std::sync::Arc<std::io::Error>>() => Ok(CargoConfig {
            unreadable: true,
            ..Default::default()
        }),
        Err(_) => Err(anyhow!("unreadable Cargo config")),
    }
}

fn load_merged(root: &Path, workspace: &Path, sources: &SourceStore) -> Result<CargoConfig> {
    let mut layers = Layers::default();
    let dirs = workspace
        .ancestors()
        .take_while(|dir| dir.starts_with(root))
        .collect::<Vec<_>>();
    for dir in dirs.into_iter().rev() {
        if let Some((path, config)) = read(dir, sources)? {
            layers.expand(path, config, root, sources, 0)?;
        }
    }
    layers.known.patches = toml::Value::Table(layers.patch).try_into()?;
    Ok(layers.known)
}

impl Layers {
    fn expand(
        &mut self,
        path: PathBuf,
        config: Config,
        root: &Path,
        sources: &SourceStore,
        depth: usize,
    ) -> Result<()> {
        anyhow::ensure!(depth < 8, "Cargo include depth exceeded");
        // An invalid layer must fail even when a later include or inline
        // table would overwrite the offending key.
        if !config.patch.is_empty() {
            let _: BTreeMap<String, super::edges::Specs> =
                toml::Value::Table(config.patch.clone()).try_into()?;
        }
        for value in config.include {
            let (include, optional) = match value {
                Include::Required(path) => (path, false),
                Include::Detailed { path, optional } => (path, optional),
            };
            let include = no_mistakes_core::codebase::ts_resolver::normalize_path(
                &path.with_file_name(include),
            );
            if !include.starts_with(root) {
                // Only metadata crosses the repository boundary. A missing entry or
                // a non-directory parent proves the optional layer cannot exist.
                match std::fs::metadata(&include) {
                    Ok(metadata) if metadata.is_file() => {}
                    Err(error)
                        if optional
                            && matches!(
                                error.kind(),
                                ErrorKind::NotFound | ErrorKind::NotADirectory
                            ) =>
                    {
                        continue
                    }
                    _ => {
                        self.known.unreadable = true;
                        continue;
                    }
                }
                // Unknown values can replace any earlier key. Later inline indexes
                // still prove direct registry matches, but patch selectors may be inherited.
                self.known.unknown = true;
                self.known.registries.clear();
                self.patch.clear();
                continue;
            }
            match read_exact(&include, sources)? {
                Some(nested) => self.expand(include, nested, root, sources, depth + 1)?,
                None => self.known.unreadable |= !optional,
            }
        }
        self.known.registries.extend(
            config
                .registries
                .into_iter()
                .filter_map(|(name, definition)| definition.index.map(|index| (name, index))),
        );
        merge(&mut self.patch, config.patch);
        Ok(())
    }
}

// Only configuration tables inherit fields. Manifest patch entries are
// replaced as whole specs after the configuration has been assembled.
fn merge(base: &mut toml::Table, overlay: toml::Table) {
    for (key, value) in overlay {
        match (base.get_mut(&key), value) {
            (Some(toml::Value::Table(table)), toml::Value::Table(next)) => merge(table, next),
            (_, value) => {
                base.insert(key, value);
            }
        }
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

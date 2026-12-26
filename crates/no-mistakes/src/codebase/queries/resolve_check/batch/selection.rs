use super::{find_tsconfig_from_normalized_visible, load_tsconfig_with_sources, TsConfig};
use std::path::Path;

pub(super) fn group_configs<'a>(
    files: impl ExactSizeIterator<Item = &'a Path>,
    explicit: Option<(TsConfig, bool)>,
    visible: &crate::fx::PathSet,
    root: &Path,
    sources: &crate::codebase::ts_source::SourceStore,
) -> (Vec<(TsConfig, bool)>, Vec<usize>) {
    if let Some(config) = explicit {
        return (vec![config], vec![0; files.len()]);
    }
    let mut policies = crate::fx::fx_map();
    let mut configs = Vec::new();
    let mut assignments = Vec::with_capacity(files.len());
    for file in files {
        let path = find_tsconfig_from_normalized_visible(file, visible);
        // Without a config the importer itself defines the fallback directory.
        let key = path.clone().unwrap_or_else(|| file.to_owned());
        let index = *policies.entry(key).or_insert_with(|| {
            configs.push(nearest_config(path.as_deref(), file, root, sources));
            configs.len() - 1
        });
        assignments.push(index);
    }
    (configs, assignments)
}

fn nearest_config(
    path: Option<&Path>,
    importer: &Path,
    root: &Path,
    sources: &crate::codebase::ts_source::SourceStore,
) -> (TsConfig, bool) {
    let dir = if let Some(path) = path {
        if let Ok(config) = load_tsconfig_with_sources(path, Some(sources)) {
            return config;
        }
        root
    } else {
        importer
    };
    (
        TsConfig {
            dir: dir.to_owned(),
            paths_dir: dir.to_owned(),
            ..Default::default()
        },
        false,
    )
}

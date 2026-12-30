/// What a chain that uses `${configDir}` needs: its result differs with the
/// folder of the config that is loaded, so it is evaluated once per folder.
#[derive(Default)]
struct ByConfigFolder {
    states: BTreeMap<(PathBuf, PathBuf), LoadedConfig>,
    // Kept so that evaluating for another folder does not read the file again.
    values: BTreeMap<PathBuf, std::sync::Arc<serde_json::Value>>,
}

impl CatalogBuilder<'_> {
    /// An earlier load of `path` for this folder, reporting its problems again.
    fn cached_load(
        &mut self,
        path: &Path,
        config_dir: &Path,
    ) -> Option<Result<EffectiveConfig, String>> {
        let state = self.states.get(path).or_else(|| {
            if self.by_folder.states.is_empty() {
                return None;
            }
            let key = (path.to_path_buf(), config_dir.to_path_buf());
            self.by_folder.states.get(&key)
        })?;
        self.diagnostics.extend(state.diagnostics.iter().cloned());
        Some(state.result.clone())
    }

    /// A failed load is kept by path: which files a chain reads and what makes
    /// it fail do not depend on the folder, as `extends` starts at its holder.
    fn cache_load(&mut self, path: PathBuf, config_dir: &Path, loaded: LoadedConfig) {
        if matches!(&loaded.result, Ok(config) if config.uses_config_dir) {
            let key = (path, config_dir.to_path_buf());
            self.by_folder.states.insert(key, loaded);
        } else {
            self.states.insert(path, loaded);
        }
    }

    fn read_config(&self, path: &Path) -> Result<std::sync::Arc<serde_json::Value>, String> {
        if let Some(value) = self.by_folder.values.get(path) {
            return Ok(value.clone());
        }
        let content = match self.sources {
            Some(sources) => match sources.read_path(path) {
                Ok(content) => content,
                Err(error) => {
                    let Some(target) = sources
                        .has_directory_links()
                        .then(|| sources.project_linked_path(path))
                        .flatten()
                    else {
                        return Err(format!("reading {}: {error}", path.display()));
                    };
                    match sources.read_path(&target) {
                        Ok(content) => content,
                        Err(target_error) => {
                            return Err(format!("reading {}: {target_error}", target.display()));
                        }
                    }
                }
            },
            None => match std::fs::read_to_string(path) {
                Ok(content) => std::sync::Arc::<str>::from(content),
                Err(error) => return Err(format!("reading {}: {error}", path.display())),
            },
        };
        let value: Option<serde_json::Value> = match jsonc_parser::parse_to_serde_value(
            &content,
            &jsonc_parser::ParseOptions::default(),
        ) {
            Ok(value) => value,
            Err(error) => return Err(format!("parsing {}: {error}", path.display())),
        };
        Ok(std::sync::Arc::new(
            value.unwrap_or(serde_json::Value::Null),
        ))
    }
}

fn mentions_config_dir(value: &serde_json::Value) -> bool {
    match value {
        serde_json::Value::String(value) => value.contains(CONFIG_DIR),
        serde_json::Value::Array(values) => values.iter().any(mentions_config_dir),
        serde_json::Value::Object(values) => values.values().any(mentions_config_dir),
        _ => false,
    }
}

/// What a chain that uses `${configDir}` needs: its result differs with the
/// folder of the config that is loaded, so it is evaluated once per folder.
#[derive(Default)]
struct ByConfigFolder {
    states: BTreeMap<(PathBuf, PathBuf), EffectiveConfig>,
    // Kept so that evaluating for another folder does not read the file again.
    values: BTreeMap<PathBuf, std::sync::Arc<serde_json::Value>>,
}

impl CatalogBuilder<'_> {
    #[doc(hidden)]
    pub fn load_effective(&mut self, path: &Path) -> Result<EffectiveConfig, String> {
        let path = normalize_path(path);
        let config_dir = parent_dir(&path);
        self.load_for(path, &config_dir)
    }

    /// `config_dir` is the folder of the config that is loaded as a project,
    /// which is not the folder of `path` when `path` is one of its bases.
    fn load_for(&mut self, path: PathBuf, config_dir: &Path) -> Result<EffectiveConfig, String> {
        let identity = match real_path(&path) {
            Some(path) => path,
            None => return Err(format!("cannot resolve {}", path.display())),
        };
        if let Some(state) = self.states.get(&path) {
            return state.clone();
        }
        if !self.by_folder.states.is_empty() {
            let key = (path.clone(), config_dir.to_path_buf());
            if let Some(state) = self.by_folder.states.get(&key) {
                return Ok(state.clone());
            }
        }
        if !self.loading.insert(identity.clone()) {
            return Err(format!(
                "tsconfig.extends cycle detected at {}",
                path.display()
            ));
        }
        let result = self.parse_effective(&path, config_dir);
        self.loading.remove(&identity);
        match &result {
            Ok(config) if config.uses_config_dir => {
                let key = (path, config_dir.to_path_buf());
                self.by_folder.states.insert(key, config.clone());
            }
            _ => {
                self.states.insert(path, result.clone());
            }
        }
        result
    }

    fn read_config(&self, path: &Path) -> Result<std::sync::Arc<serde_json::Value>, String> {
        if let Some(value) = self.by_folder.values.get(path) {
            return Ok(value.clone());
        }
        let content = match self.sources {
            Some(sources) => match sources.read_path(path) {
                Ok(content) => content,
                Err(error) => return Err(format!("reading {}: {error}", path.display())),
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
        Ok(std::sync::Arc::new(value.unwrap_or(serde_json::Value::Null)))
    }

    fn parse_effective(
        &mut self,
        path: &Path,
        config_dir: &Path,
    ) -> Result<EffectiveConfig, String> {
        let dir = parent_dir(path);
        let value = self.read_config(path)?;
        let mut effective = EffectiveConfig::new(path.to_path_buf(), dir.clone());
        effective.config_dir = config_dir.to_path_buf();
        effective.uses_config_dir = mentions_config_dir(&value);
        for extends in extends_values(&value, path)? {
            let package_extends = is_package_extends(&dir, &extends);
            let base = match self.resolve_extends(&dir, &extends) {
                Ok(base) => base,
                Err(error) if package_extends => {
                    self.invalid_config(path, error);
                    continue;
                }
                Err(error) => return Err(error),
            };
            let base = match self.load_for(normalize_path(&base), config_dir) {
                Ok(base) => base,
                Err(error) if package_extends => {
                    self.invalid_config(
                        path,
                        format!("loading extended tsconfig {}: {error}", base.display()),
                    );
                    continue;
                }
                Err(error) => {
                    return Err(format!(
                        "loading extended tsconfig {}: {error}",
                        base.display()
                    ));
                }
            };
            effective.inherit(base);
        }
        effective.apply_own(&value, path, &dir, &|reference| {
            self.resolve_config_value(&dir, reference)
        })?;
        if effective.uses_config_dir {
            self.by_folder.values.insert(path.to_path_buf(), value);
        }
        Ok(effective)
    }

    fn queue_references(
        &mut self,
        path: &Path,
        references: &[PathBuf],
        referenced_configs: &mut BTreeSet<PathBuf>,
        pending: &mut Vec<PathBuf>,
    ) {
        for reference in references {
            let lexical = normalize_path(reference);
            match real_path(&lexical) {
                Some(reference) if !reference.starts_with(&self.root_real) => {
                    self.diagnostics.insert(TsConfigDiagnostic::config(
                        TsConfigDiagnosticKind::InvalidReference,
                        path,
                        format!(
                            "referenced config {} is outside configured analysis roots",
                            lexical.display()
                        ),
                    ));
                }
                Some(_) if !self.is_visible(&lexical) => {
                    self.diagnostics.insert(TsConfigDiagnostic::config(
                        TsConfigDiagnosticKind::InvalidReference,
                        path,
                        format!(
                            "referenced config {} is not in the visible analysis paths",
                            lexical.display()
                        ),
                    ));
                }
                Some(_) => {
                    referenced_configs.insert(lexical.clone());
                    pending.push(lexical);
                }
                None => {
                    self.diagnostics.insert(TsConfigDiagnostic::config(
                        TsConfigDiagnosticKind::InvalidReference,
                        path,
                        format!("referenced config {} does not exist", lexical.display()),
                    ));
                }
            }
        }
    }
}

fn parent_dir(path: &Path) -> PathBuf {
    path.parent()
        .expect("tsconfig paths are files, so they always have a parent directory")
        .to_path_buf()
}

fn mentions_config_dir(value: &serde_json::Value) -> bool {
    match value {
        serde_json::Value::String(value) => value.contains(CONFIG_DIR),
        serde_json::Value::Array(values) => values.iter().any(mentions_config_dir),
        serde_json::Value::Object(values) => values.values().any(mentions_config_dir),
        _ => false,
    }
}

fn is_package_extends(dir: &Path, value: &str) -> bool {
    let value = expand_config_dir(value, dir);
    !value.starts_with('.') && !Path::new(&value).is_absolute()
}

fn forced_effective_config(root: &Path, path: &Path) -> Option<EffectiveConfig> {
    let path = normalize_path(path);
    let mut builder = CatalogBuilder::new(root, std::slice::from_ref(&path), std::slice::from_ref(&path), None, None);
    builder.load_effective(&path).ok()
}

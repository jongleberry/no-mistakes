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
        if let Some(result) = self.cached_load(&path, config_dir) {
            return result;
        }
        if !self.loading.insert(identity.clone()) {
            return Err(format!(
                "tsconfig.extends cycle detected at {}",
                path.display()
            ));
        }
        // Several configs can extend this one. Each must report its problems, so
        // the cache keeps what this load added next to its result.
        let outer = std::mem::take(&mut self.diagnostics);
        let result = self.parse_effective(&path, config_dir);
        let diagnostics = std::mem::replace(&mut self.diagnostics, outer);
        self.diagnostics.extend(diagnostics.iter().cloned());
        self.loading.remove(&identity);
        let loaded = LoadedConfig { result: result.clone(), diagnostics };
        self.cache_load(path, config_dir, loaded);
        result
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
        // Record direct inputs before inheritance can fail on a missing base.
        let inputs = extends_values(&value, path)?.into_iter().map(|raw| {
            let resolved = self.resolve_extends(&dir, &raw);
            (raw, resolved)
        }).collect::<Vec<_>>();
        self.direct_inputs.insert(path.to_owned(), inputs.clone());
        for (extends, resolved) in inputs {
            let package_extends = is_package_extends(&dir, &extends);
            let base = match resolved {
                Ok(base) => base,
                Err(error) if package_extends => {
                    effective.missing_base();
                    self.invalid_config(path, error);
                    continue;
                }
                Err(error) => return Err(error),
            };
            let base_path = normalize_path(&base);
            let base = match self.load_for(base_path.clone(), config_dir) {
                Ok(base) => base,
                Err(error) if package_extends => {
                    effective.missing_base();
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
            self.record_linked_extends(&base_path, &mut effective);
        }
        effective.apply_own(&value, path, &dir, &|reference| {
            self.resolve_config_value(&dir, reference)
        })?;
        if effective.uses_config_dir {
            self.by_folder.values.insert(path.to_path_buf(), value);
        }
        Ok(effective)
    }

    /// Return the references that can be loaded and report the others.
    fn valid_references(&mut self, path: &Path, references: &[PathBuf]) -> Vec<PathBuf> {
        let mut valid = Vec::new();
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
                Some(_) => valid.push(lexical),
                None => {
                    self.diagnostics.insert(TsConfigDiagnostic::config(
                        TsConfigDiagnosticKind::InvalidReference,
                        path,
                        format!("referenced config {} does not exist", lexical.display()),
                    ));
                }
            }
        }
        valid
    }
}

fn parent_dir(path: &Path) -> PathBuf {
    path.parent()
        .expect("tsconfig paths are files, so they always have a parent directory")
        .to_path_buf()
}

fn is_package_extends(dir: &Path, value: &str) -> bool {
    let value = expand_config_dir(value, dir);
    !value.starts_with('.') && !Path::new(&value).is_absolute()
}

fn forced_effective_config(
    root: &Path,
    path: &Path,
) -> (Option<EffectiveConfig>, BTreeSet<TsConfigDiagnostic>) {
    let path = normalize_path(path);
    let mut builder = CatalogBuilder::new(
        root,
        std::slice::from_ref(&path),
        std::slice::from_ref(&path),
        None,
        None,
    );
    let effective = match builder.load_effective(&path) {
        Ok(effective) => Some(effective),
        Err(error) => {
            builder.invalid_config(&path, error);
            None
        }
    };
    (effective, builder.diagnostics)
}

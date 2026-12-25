struct LoadedConfig {
    result: Result<EffectiveConfig, String>,
    diagnostics: BTreeSet<TsConfigDiagnostic>,
}

/// The problems of a config that only the scan for nested configs reaches.
/// Repositories keep broken configs as fixtures, so a report names one only
/// when the query reads a file that the config decides, or would decide.
struct HeldConfig {
    path: PathBuf,
    /// Lexical and canonical folder pairs whose files this config affects.
    dirs: Vec<(PathBuf, PathBuf)>,
    /// It could not be loaded, so it owns no file.
    broken: bool,
    diagnostics: Vec<TsConfigDiagnostic>,
}

fn dir_pair(config: &Path) -> (PathBuf, PathBuf) {
    let dir = config.parent().unwrap_or(config).to_path_buf();
    let real = real_path(&dir).unwrap_or_else(|| dir.clone());
    (dir, real)
}

impl CatalogBuilder<'_> {
    /// Load one catalog candidate with its valid references. A rooted config
    /// reports its problems in every report and a broken one blocks ownership
    /// across its folder, as in the legacy catalog. Any other config was never
    /// loaded there, so its problems are held back and block nothing.
    fn load_candidate(
        &mut self,
        path: &Path,
        rooted: bool,
    ) -> Option<(EffectiveConfig, Vec<PathBuf>)> {
        let outer = std::mem::take(&mut self.diagnostics);
        let exists = real_path(path).is_some();
        let result = if exists {
            self.load_effective(path)
        } else {
            Err("config file does not exist or cannot be canonicalized".to_string())
        };
        let loaded = match result {
            Ok(effective) => {
                let references = self.valid_references(path, &effective.references);
                Some((effective, references))
            }
            Err(error) => {
                self.invalid_config(path, error);
                if rooted && exists {
                    self.broken_dirs.insert(dir_pair(path).1);
                }
                None
            }
        };
        let own = std::mem::replace(&mut self.diagnostics, outer);
        if rooted {
            self.diagnostics.extend(own);
            return loaded;
        }
        // A rooted config can extend the same base and already report it.
        let diagnostics = own.difference(&self.diagnostics).cloned().collect::<Vec<_>>();
        if !diagnostics.is_empty() {
            self.held.push(HeldConfig {
                path: path.to_path_buf(),
                dirs: vec![dir_pair(path)],
                broken: loaded.is_none(),
                diagnostics,
            });
        }
        loaded
    }

    /// A project that refers to a broken config lost part of itself, so files
    /// in the referring folder are affected as well.
    fn follow_broken_references(&mut self, configs: &[CatalogConfig]) {
        for held in self.held.iter_mut().filter(|held| held.broken) {
            held.dirs.extend(
                configs
                    .iter()
                    .filter(|config| config.references.contains(&held.path))
                    .map(|config| dir_pair(&config.path)),
            );
        }
    }
}

impl TsConfigCatalog {
    /// Record the held-back problems of every config that decides one of
    /// `files`, or that sits in a folder above one with no nearer config. Those
    /// files can resolve with missing or wrong aliases.
    pub fn record_held_configs<'a>(&self, files: impl IntoIterator<Item = &'a Path> + Clone) {
        for diagnostic in self.held_diagnostics(files) {
            self.push_diagnostic(diagnostic);
        }
    }

    fn held_diagnostics<'a>(
        &self,
        files: impl IntoIterator<Item = &'a Path> + Clone,
    ) -> Vec<TsConfigDiagnostic> {
        self.held
            .iter()
            .filter(|held| {
                let owner = self.configs.iter().position(|config| config.path == held.path);
                files
                    .clone()
                    .into_iter()
                    .any(|file| self.is_affected_by(held, owner, file))
            })
            .flat_map(|held| held.diagnostics.iter().cloned())
            .collect()
    }

    fn is_affected_by(&self, held: &HeldConfig, owner: Option<usize>, file: &Path) -> bool {
        if !is_config_source(file, true) {
            return false;
        }
        let folder = held
            .dirs
            .iter()
            .filter(|(dir, real)| file.starts_with(dir) || file.starts_with(real))
            .map(|(_, real)| path_depth(real))
            .max();
        // A referenced config can own files outside its folder. Test its own
        // patterns first: selecting a config for every file is slow.
        let claims = owner.is_some_and(|index| self.configs[index].owns_source(file));
        if folder.is_none() && !claims {
            return false;
        }
        match self.silent_selection(file) {
            Some(index) if Some(index) == owner => true,
            Some(index) => {
                folder.is_some_and(|depth| self.configs[index].matcher.ownership_depth() <= depth)
            }
            None => folder.is_some(),
        }
    }
}

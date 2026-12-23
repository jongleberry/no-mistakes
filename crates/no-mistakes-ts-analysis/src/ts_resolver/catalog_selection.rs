impl TsConfigCatalog {
    /// Catalog order matches `resolver_scope_index_for`.
    pub fn config_paths(&self) -> Vec<(usize, PathBuf)> {
        self.configs
            .iter()
            .enumerate()
            .map(|(index, config)| (index, config.path.clone()))
            .collect()
    }

    fn verbatim_module_syntax_at(&self, selection: Option<usize>) -> bool {
        selection.is_some_and(|index| self.configs[index].verbatim_module_syntax)
    }

    fn module_at(&self, selection: Option<usize>) -> Option<&str> {
        selection.and_then(|index| self.configs[index].module.as_deref())
    }

    fn selection(&self, importing_file: &Path) -> Option<usize> {
        if self.forced {
            return (!self.configs.is_empty()).then_some(0);
        }
        let importing_file = real_path(importing_file).unwrap_or_else(|| normalize_path(importing_file));
        let applicable = self.applicable_configs(&importing_file);
        let selected = self.deepest_unique(importing_file.as_path(), &applicable);
        match selected {
            Some(index) if !self.blocked_by_broken_boundary(&importing_file, self.configs[index].matcher.ownership_depth()) => {
                Some(index)
            }
            Some(_) => None,
            None => self.nearest_fallback(&importing_file),
        }
    }

    fn nearest_fallback(&self, file: &Path) -> Option<usize> {
        for dir in file.ancestors() {
            let Some(indexes) = self.fallback_by_dir.get(dir) else {
                continue;
            };
            let valid = indexes
                .iter()
                .map(|index| (*index, &self.configs[*index]))
                .collect::<Vec<_>>();
            let depth = valid.first().map(|(_, config)| config.matcher.ownership_depth());
            if depth.is_none_or(|depth| self.blocked_by_broken_boundary(file, depth)) {
                return None;
            }
            if valid.len() == 1 {
                return Some(valid[0].0);
            }
            if let Some(selected) = self.fallback_within_shared_dir(&valid) {
                return Some(selected);
            }
            // Several configs in one directory with no deterministic alias
            // choice must not drop every project alias: continue upward the
            // way the legacy nearest-config walk did.
        }
        None
    }

    /// Pick one config out of several in the same directory, preferring the
    /// projection that keeps the most aliases resolvable. The primary
    /// `tsconfig.json` (else `jsconfig.json`) wins when it declares aliases
    /// itself or through `extends`; otherwise the referenced siblings win when
    /// they all share one alias projection; anything else is ambiguous and the
    /// caller continues to an ancestor directory.
    fn fallback_within_shared_dir(&self, valid: &[(usize, &CatalogConfig)]) -> Option<usize> {
        let primary = valid
            .iter()
            .find(|(_, config)| config.path.file_name() == Some(std::ffi::OsStr::new("tsconfig.json")))
            .or_else(|| {
                valid
                    .iter()
                    .find(|(_, config)| config.path.file_name() == Some(std::ffi::OsStr::new("jsconfig.json")))
            })?;
        if !primary.1.config.paths.is_empty() {
            return Some(primary.0);
        }
        // `valid` is catalog-ordered (sorted by config path), so the choice
        // does not depend on the order references are written in.
        let referenced = valid
            .iter()
            .filter(|(_, config)| {
                config.path != primary.1.path && primary.1.references.contains(&config.path)
            })
            .copied()
            .collect::<Vec<_>>();
        let first = referenced.first()?;
        if first.1.config.paths.is_empty() {
            return None;
        }
        let shared = referenced.iter().all(|(_, config)| {
            config.config.paths == first.1.config.paths
                && config.config.paths_dir == first.1.config.paths_dir
                && config.config.base_url == first.1.config.base_url
        });
        shared.then_some(first.0)
    }

    fn deepest_unique(&self, file: &Path, matches: &[(usize, &CatalogConfig)]) -> Option<usize> {
        let deepest = matches.iter().map(|(_, config)| config.matcher.ownership_depth()).max()?;
        let candidates = matches
            .iter()
            .filter(|(_, config)| config.matcher.ownership_depth() == deepest)
            .map(|(index, _)| *index)
            .collect::<Vec<_>>();
        (candidates.len() == 1).then_some(candidates[0]).or_else(|| {
            self.ambiguous(file, &candidates);
            None
        })
    }

    fn blocked_by_broken_boundary(&self, file: &Path, owner_depth: usize) -> bool {
        self.broken_dirs
            .iter()
            .filter(|dir| file.starts_with(dir))
            .map(|dir| path_depth(dir))
            .max()
            .is_some_and(|broken_depth| broken_depth >= owner_depth)
    }

    fn ambiguous(&self, file: &Path, indexes: &[usize]) {
        let mut candidates = indexes.iter().map(|index| self.configs[*index].path.clone()).collect::<Vec<_>>();
        candidates.sort();
        self.push_diagnostic(TsConfigDiagnostic {
            kind: TsConfigDiagnosticKind::AmbiguousOwnership,
            config: None,
            file: Some(file.to_path_buf()),
            detail: "multiple TypeScript configs claim this source at the same directory depth".to_string(),
            candidates,
        });
    }

    fn push_diagnostic(&self, diagnostic: TsConfigDiagnostic) {
        self.diagnostics
            .lock()
            .expect("tsconfig catalog diagnostics mutex poisoned")
            .insert(diagnostic);
    }
}

impl ConfigMatcher {
    fn all(dir: PathBuf) -> Self {
        let real_dir = real_path(&dir).unwrap_or_else(|| dir.clone());
        Self { dir, real_dir, files: None, includes: None, excludes: Vec::new(), out_dir: None, allow_js: true }
    }

    fn ownership_depth(&self) -> usize {
        path_depth(&self.real_dir)
    }

    fn owns_source(&self, file: &Path) -> bool {
        let lexical = file
            .strip_prefix(&self.real_dir)
            .map(|relative| self.dir.join(relative));
        self.owns(lexical.as_deref().unwrap_or(file))
    }

    fn owns(&self, file: &Path) -> bool {
        if matches!(self.files.as_ref(), Some(files) if files.contains(file)) {
            return true;
        }
        // TypeScript unions `files` and `include`. `files` is exclusive only
        // when `include` is absent.
        if (self.files.is_some() && self.includes.is_none())
            || !is_config_source(file, self.allow_js)
            || (!file.starts_with(&self.dir) && self.includes.is_none())
            || self.out_dir.as_ref().is_some_and(|out_dir| file.starts_with(out_dir))
        {
            return false;
        }
        self.includes
            .as_ref()
            .map(|rules| rules.iter().any(|rule| rule.matches(file)))
            .unwrap_or(true)
            && !self.excludes.iter().any(|rule| rule.matches(file))
    }
}

impl GlobRule {
    fn new(base: &Path, value: &str) -> Option<Self> {
        let value = RepoPath::slash_portable_display(Path::new(value));
        let value = value.trim_start_matches("./");
        let absolute = Path::new(value).is_absolute();
        let allow_parent = value.split('/').any(|component| component == "..");
        // TypeScript treats `include: ["."]` as the configuration directory,
        // not as a literal entry that excludes every descendant source file.
        let value = if value.is_empty() || value == "." {
            "**/*".to_string()
        } else {
            value.to_string()
        };
        let value = if !value.contains('*')
            && !value.contains('?')
            && !value.contains('[')
            && Path::new(&value).extension().is_none()
        {
            format!("{}/**", value.trim_end_matches('/'))
        } else {
            value
        };
        let glob = GlobBuilder::new(&value).literal_separator(true).build().ok()?;
        Some(Self { base: base.to_path_buf(), matcher: glob.compile_matcher(), allow_parent, absolute })
    }

    fn matches(&self, path: &Path) -> bool {
        if self.absolute {
            return self.matcher.is_match(normalize_path(path));
        }
        relative_path(&self.base, path).is_some_and(|relative| {
            (self.allow_parent || !relative.starts_with("..")) && self.matcher.is_match(relative)
        })
    }
}

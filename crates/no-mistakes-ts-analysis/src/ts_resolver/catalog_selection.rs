type ReportAmbiguity<'a> = &'a dyn Fn(&Path, &[usize]);
impl TsConfigCatalog {
    fn module_at(&self, selection: Option<usize>) -> Option<&str> {
        selection.and_then(|index| self.configs[index].module.as_deref())
    }

    fn selection(&self, importing_file: &Path) -> Option<usize> {
        self.select(importing_file, &|file, candidates| {
            self.push_diagnostic(self.ambiguity(file, candidates));
        })
    }

    /// Select without recording an ambiguity, for callers that compare or
    /// inspect owners instead of resolving a file's imports.
    fn silent_selection(&self, importing_file: &Path) -> Option<usize> {
        self.select(importing_file, &|_, _| {})
    }

    fn select(&self, importing_file: &Path, ambiguous: ReportAmbiguity<'_>) -> Option<usize> {
        if self.forced {
            return (!self.configs.is_empty()).then_some(0);
        }
        let importing_file = real_path(importing_file).unwrap_or_else(|| normalize_path(importing_file));
        if let Some(selected) = self.selections.get(&importing_file) {
            return *selected;
        }
        // A silent ownership probe must never suppress a later ambiguity.
        let reported = std::cell::Cell::new(false);
        let selected = self.select_uncached(&importing_file, &|file, candidates| {
            reported.set(true);
            ambiguous(file, candidates);
        });
        if !reported.get() {
            self.selections.insert(importing_file, selected);
        }
        selected
    }

    fn select_uncached(&self, importing_file: &Path, ambiguous: ReportAmbiguity<'_>) -> Option<usize> {
        #[cfg(any(test, feature = "test-instrumentation"))]
        catalog_membership_work::record_selection();
        let applicable = self.applicable_configs(importing_file);
        let contested = std::cell::RefCell::new(Vec::new());
        let selected = self.deepest_unique(importing_file, &applicable, &|_, candidates| {
            contested.replace(candidates.to_vec());
        });
        let contested = contested.into_inner();
        match selected {
            Some(index) if !self.blocked_by_broken_boundary(importing_file, self.configs[index].matcher.ownership_depth()) => {
                return Some(index);
            }
            // A broken folder below that owner cuts it off, but not a config
            // between the broken folder and the file.
            Some(_) if !self.covering_ownership => return None,
            _ => {}
        }
        let selected = self.nearest_fallback(importing_file, ambiguous);
        // Several configs cover the file. When the directory rules still pick
        // one of them, the file has its aliases and nothing is lost.
        let decided = self.covering_ownership
            && selected.is_some_and(|index| contested.contains(&index));
        if !contested.is_empty() && !decided {
            ambiguous(importing_file, &contested);
        }
        selected
    }

    fn deepest_unique(
        &self,
        file: &Path,
        matches: &[(usize, &CatalogConfig)],
        ambiguous: ReportAmbiguity<'_>,
    ) -> Option<usize> {
        let deepest = matches.iter().map(|(_, config)| config.matcher.ownership_depth()).max()?;
        let candidates = matches
            .iter()
            .filter(|(_, config)| config.matcher.ownership_depth() == deepest)
            .map(|(index, _)| *index)
            .collect::<Vec<_>>();
        let candidates = self.prefer_rooted(candidates);
        (candidates.len() == 1).then_some(candidates[0]).or_else(|| {
            ambiguous(file, &candidates);
            None
        })
    }

    /// A config that only the scan reaches must not compete with a rooted one
    /// in the same directory, which is the only one the legacy catalog knows.
    fn prefer_rooted(&self, candidates: Vec<usize>) -> Vec<usize> {
        let rooted = candidates
            .iter()
            .copied()
            .filter(|index| self.configs[*index].rooted)
            .collect::<Vec<_>>();
        if rooted.is_empty() { candidates } else { rooted }
    }

    fn blocked_by_broken_boundary(&self, file: &Path, owner_depth: usize) -> bool {
        self.broken_dirs
            .iter()
            .filter(|dir| file.starts_with(dir))
            .map(|dir| path_depth(dir))
            .max()
            .is_some_and(|broken_depth| broken_depth >= owner_depth)
    }

    fn ambiguity(&self, file: &Path, indexes: &[usize]) -> TsConfigDiagnostic {
        let mut candidates = indexes.iter().map(|index| self.configs[*index].path.clone()).collect::<Vec<_>>();
        candidates.sort();
        TsConfigDiagnostic {
            kind: TsConfigDiagnosticKind::AmbiguousOwnership,
            config: None,
            file: Some(file.to_path_buf()),
            line: None,
            detail: "multiple TypeScript configs claim this source at the same directory depth".to_string(),
            candidates,
        }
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

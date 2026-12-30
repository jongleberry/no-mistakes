type ReportAmbiguity<'a> = &'a dyn Fn(&Path, &[usize]);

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
        self.select(importing_file, real_path, &|file, candidates| {
            self.push_diagnostic(self.ambiguity(file, candidates));
        })
    }

    /// Select without recording an ambiguity, for callers that compare or
    /// inspect owners instead of resolving a file's imports.
    fn silent_selection(&self, importing_file: &Path) -> Option<usize> {
        self.select(importing_file, real_path, &|_, _| {})
    }

    fn select(&self, importing_file: &Path, canonical: impl FnOnce(&Path) -> Option<PathBuf>, ambiguous: ReportAmbiguity<'_>) -> Option<usize> {
        if self.forced {
            return (!self.configs.is_empty()).then_some(0);
        }
        let importing_file = canonical(importing_file).unwrap_or_else(|| normalize_path(importing_file));
        let applicable = self.applicable_configs(&importing_file);
        let contested = std::cell::RefCell::new(Vec::new());
        let selected = self.deepest_unique(&importing_file, &applicable, &|_, candidates| {
            contested.replace(candidates.to_vec());
        });
        let contested = contested.into_inner();
        match selected {
            Some(index) if self.is_owner_unblocked(&importing_file, index) => {
                return Some(index);
            }
            // A broken folder below that owner cuts it off, but not a config
            // between the broken folder and the file.
            Some(_) if !self.covering_ownership => return None,
            _ => {}
        }
        let selected = self.nearest_fallback(&importing_file, ambiguous);
        // Several configs cover the file. When the directory rules still pick
        // one of them, the file has its aliases and nothing is lost.
        let decided = self.covering_ownership
            && selected.is_some_and(|index| contested.contains(&index));
        if !contested.is_empty() && !decided {
            ambiguous(&importing_file, &contested);
        }
        selected
    }

    fn deepest_rooted_candidates(&self, matches: &[(usize, &CatalogConfig)]) -> Vec<usize> {
        let Some(deepest) = matches.iter().map(|(_, c)| c.matcher.ownership_depth()).max() else {
            return Vec::new();
        };
        self.prefer_rooted(matches.iter().filter(|(_, c)| c.matcher.ownership_depth() == deepest).map(|(i, _)| *i).collect())
    }

    fn is_owner_unblocked(&self, file: &Path, index: usize) -> bool {
        !self.blocked_by_broken_boundary(file, self.configs[index].matcher.ownership_depth())
    }

    fn deepest_unique(&self, file: &Path, matches: &[(usize, &CatalogConfig)], ambiguous: ReportAmbiguity<'_>) -> Option<usize> {
        let candidates = self.deepest_rooted_candidates(matches);
        if candidates.is_empty() { return None; }
        (candidates.len() == 1).then_some(candidates[0]).or_else(|| { ambiguous(file, &candidates); None })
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

    pub fn push_diagnostic(&self, diagnostic: TsConfigDiagnostic) {
        self.diagnostics
            .lock()
            .expect("tsconfig catalog diagnostics mutex poisoned")
            .insert(diagnostic);
    }
}

impl ConfigMatcher {
    fn all(dir: PathBuf) -> Self {
        let real_dir = real_path(&dir).unwrap_or_else(|| dir.clone());
        Self { dir, real_dir, files: None, includes: None, excludes: Vec::new(), out_dir: None, root_dir: None, allow_js: true, linked: None }
    }

    fn ownership_depth(&self) -> usize {
        path_depth(&self.real_dir)
    }

    fn owns_source(&self, file: &Path) -> bool {
        let lexical = file.strip_prefix(&self.real_dir).map(|relative| self.dir.join(relative));
        self.owns(lexical.as_deref().unwrap_or(file)) || self.linked.as_ref().is_some_and(|l| l.matches(file))
    }

    fn owns(&self, file: &Path) -> bool {
        if matches!(self.files.as_ref(), Some(files) if files.contains(file)) {
            return true;
        }
        // TypeScript unions `files` and `include`. `files` is exclusive only
        // when `include` is absent.
        let excluded_by_out_dir = self.out_dir.as_ref().is_some_and(|out| {
            file.starts_with(out) && !self.root_dir.as_ref().is_some_and(|root| root.starts_with(out) && file.starts_with(root) && (root != out || is_ts_only_source(file)))
        });
        if (self.files.is_some() && self.includes.is_none())
            || !is_config_source(file, self.allow_js)
            || (!file.starts_with(&self.dir) && self.includes.is_none())
            || excluded_by_out_dir { return false; }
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
        // TypeScript treats `include: ["."]` as the configuration directory,
        // not as a literal entry that excludes every descendant source file.
        let value = if value.is_empty() || value == "." {
            "**/*".to_string()
        } else {
            value.to_string()
        };
        // TypeScript infers a directory from the last component. A wildcard
        // in a parent selects directories without limiting their descendants.
        let last = value.trim_end_matches('/').rsplit('/').next().unwrap_or_default();
        let value = if !last.contains(['*', '?', '['])
            && Path::new(&value).extension().is_none()
        {
            format!("{}/**", value.trim_end_matches('/'))
        } else {
            value
        };
        let (base, pattern) = glob_base(base, &value);
        let glob = GlobBuilder::new(pattern).literal_separator(true).build().ok()?;
        Some(Self { base, matcher: glob.compile_matcher(), absolute })
    }

    fn matches(&self, path: &Path) -> bool {
        if self.absolute {
            return self.matcher.is_match(normalize_path(path));
        }
        normalize_path(path).strip_prefix(&self.base)
            .is_ok_and(|relative| self.matcher.is_match(relative))
    }
}

fn is_ts_only_source(file: &Path) -> bool {
    file.extension().and_then(|ext| ext.to_str())
        .is_some_and(|ext| matches!(ext.to_ascii_lowercase().as_str(), "ts" | "tsx" | "mts" | "cts"))
}

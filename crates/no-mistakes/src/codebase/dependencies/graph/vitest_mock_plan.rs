/// Resolved per-file Vitest hoisted mock boundaries for test-plan narrowing.
#[derive(Debug, Clone, Default)]
pub struct ResolvedVitestMockFacts {
    pub full_mocks: FxHashSet<PathBuf>,
    pub bypassed: FxHashSet<PathBuf>,
    pub has_global_bypass: bool,
}

/// Graph-scoped Vitest hoisted mock data, empty unless built with
/// [`GraphBuildPlan::vitest_mock_boundaries`].
#[derive(Debug, Clone, Default)]
pub struct VitestMockPlanData {
    files: FxHashMap<PathBuf, ResolvedVitestMockFacts>,
    erased_edges: FxHashMap<PathBuf, FxHashSet<PathBuf>>,
}

impl DepGraph {
    /// Returns whether this graph collected Vitest hoisted mock-plan facts.
    pub fn has_vitest_mock_plan(&self) -> bool {
        !self.vitest_mock_plan.files.is_empty()
    }

    /// Returns resolved Vitest mock facts for `file`, if any were collected.
    pub fn vitest_mock_facts(&self, file: &Path) -> Option<&ResolvedVitestMockFacts> {
        self.vitest_mock_plan.files.get(file)
    }

    /// Returns whether the module edge `importer -> target` comes solely from
    /// proven full isolated `vi.mock(import(...), factory)` calls in `importer`.
    pub fn is_erased_vitest_mock_edge(&self, importer: &Path, target: &Path) -> bool {
        self.vitest_mock_plan
            .erased_edges
            .get(importer)
            .is_some_and(|targets| targets.contains(target))
    }

    /// Returns all Vitest setup projects attached to this graph.
    pub fn vitest_setup_projects(&self) -> &[VitestSetupProject] {
        &self.vitest_setup_projects
    }

    fn project_vitest_mock_plan(
        &mut self,
        inputs: &GraphEdgeBuildInputs<'_>,
        facts: Option<&dyn TsFactLookup>,
        resolver: &dyn ImportResolution,
    ) {
        let Some(facts) = facts else { return };
        let drafts: Vec<_> = inputs
            .graph_files
            .indexable()
            .par_iter()
            .filter_map(|path| {
                let file = facts.get_ts_facts(path)?;
                let mut mock_facts = ResolvedVitestMockFacts::default();
                if file.parse_error.is_some() || file.operational_error.is_some() {
                    mock_facts.has_global_bypass = true;
                    return Some((path.clone(), mock_facts, Vec::new()));
                }
                let raw = file.vitest_mock_plan.as_ref()?;
                mock_facts.has_global_bypass = raw.has_global_bypass;
                let resolve_spec = |spec: &str| {
                    resolver
                        .resolve_for_load(spec, path, ImportKind::Dynamic)
                        .or_else(|| resolver.resolve_for_load(spec, path, ImportKind::Static))
                        .and_then(|target| {
                            inputs
                                .graph_files
                                .visible_path(&target)
                                .map(Path::to_path_buf)
                        })
                };
                for spec in &raw.bypassed_specifiers {
                    match resolve_spec(spec) {
                        Some(target) => {
                            mock_facts.bypassed.insert(target);
                        }
                        None => {
                            if is_possible_project_spec(spec, path, resolver, inputs.workspace) {
                                mock_facts.has_global_bypass = true;
                            }
                        }
                    }
                }
                for spec in &raw.full_hoisted_mocks {
                    if let Some(target) = resolve_spec(spec) {
                        if target != *path && !mock_facts.bypassed.contains(&target) {
                            mock_facts.full_mocks.insert(target);
                        }
                    }
                }
                let mut erased = Vec::new();
                if !mock_facts.has_global_bypass && !raw.erased_mock_specifiers.is_empty() {
                    let erased_set: FxHashSet<&str> = raw
                        .erased_mock_specifiers
                        .iter()
                        .map(String::as_str)
                        .collect();
                    for spec in &raw.erased_mock_specifiers {
                        let Some(target) = resolve_spec(spec) else {
                            continue;
                        };
                        if target == *path
                            || mock_facts.bypassed.contains(&target)
                            || !all_specifiers_erased(
                                self.import_targets.get(path.as_path()),
                                &target,
                                &erased_set,
                            )
                        {
                            continue;
                        }
                        erased.push(target);
                    }
                }
                (!mock_facts.full_mocks.is_empty()
                    || !mock_facts.bypassed.is_empty()
                    || mock_facts.has_global_bypass
                    || !erased.is_empty())
                .then_some((path.clone(), mock_facts, erased))
            })
            .collect();
        for (path, resolved, erased) in drafts {
            if !erased.is_empty() {
                self.vitest_mock_plan
                    .erased_edges
                    .entry(path.clone())
                    .or_default()
                    .extend(erased);
            }
            self.vitest_mock_plan.files.insert(path, resolved);
        }
    }
}

fn is_possible_project_spec(
    spec: &str,
    importer: &Path,
    resolver: &dyn ImportResolution,
    workspace: Option<&crate::codebase::workspace_resolution::IndexedWorkspaceMap>,
) -> bool {
    specifier_is_local(spec)
        || resolver.matches_paths_alias(spec, importer)
        || workspace.is_some_and(|w| w.recognizes_specifier_from(spec, importer))
}

fn all_specifiers_erased(
    targets: Option<&FileImportTargets>,
    target: &Path,
    erased_specs: &FxHashSet<&str>,
) -> bool {
    let Some(targets) = targets else {
        return true;
    };
    for (spec, spec_targets) in &targets.records {
        for record in spec_targets.values_by_kind() {
            let matches_target = matches!(&record.target, ImportTarget::File(p) if p.as_ref() == target)
                || record
                    .workspace_entry
                    .as_ref()
                    .is_some_and(|p| p.as_ref() == target);
            if matches_target && !erased_specs.contains(spec.as_ref()) {
                return false;
            }
        }
    }
    true
}

impl VitestSetupProject {
    /// Setup entries `(path, field)` that apply to `test` under this project's rules.
    pub fn setups_for_test<'a>(
        &'a self,
        root: &Path,
        test: &Path,
    ) -> impl Iterator<Item = &'a (PathBuf, VitestSetupField)> {
        let relative = crate::codebase::ts_source::relative_slash_path(root, test);
        let setup_rel = self
            .linked_tests
            .get(test)
            .map_or(relative, |(alias, _)| alias.clone());
        self.setups
            .iter()
            .filter(move |(_, field)| self.filter.uses_setup(&setup_rel, *field))
    }
}

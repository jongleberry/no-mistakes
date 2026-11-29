use super::*;

impl Application<'_> {
    pub(super) fn test_location(&self, file: &Path, package: &Path) -> Option<TestLocation> {
        self.layout.test_location(file, package, self.graph.rust_test_facts.explicit_test(file))
    }

    pub(super) fn subject_candidate(&self, file: &Path) -> bool {
        self.layout.handles(file) && self.package(file).is_some_and(|package| {
            !self.layout.auxiliary_integration(file, package, self.graph.rust_test_facts.explicit_test(file))
                && self.test_location(file, package).is_none()
        })
    }

    pub(super) fn expected_sources<'test>(
        &self,
        file: &Path,
        node: &NodeId,
        test: &'test TestLocation,
        tests: &FxHashMap<&Path, TestLocation>,
    ) -> Vec<&'test PathBuf> {
        let attached_to = |node: &NodeId| {
            self.graph.dependents_of_node(node).into_iter().flatten()
                .filter_map(|(parent, kind)| (*kind == EdgeKind::RustMod).then_some(parent))
        };
        let rust_sidecar = self.layout.options.language == Language::Rust && !test.integration;
        let eligible = |source: &&PathBuf| {
            self.visible.contains(source.as_path())
                && self.package(file) == self.package(source)
                && if self.inventory.contains(source.as_path()) {
                    !tests.contains_key(source.as_path())
                } else {
                    self.subject_candidate(source)
                }
        };
        let mut expected: Vec<_> = test.expected.iter().filter(eligible).filter(|source| {
            !rust_sidecar || attached_to(node).any(|parent| {
                parent.as_file() == Some(source)
                    || attached_to(&NodeId::file(source)).any(|source_parent| source_parent == parent)
            })
        }).collect();
        if expected.is_empty() {
            expected.extend(test.attached_sources.iter().filter(eligible)
                .filter(|source| attached_to(node).any(|parent| parent.as_file() == Some(source))));
        }
        expected
    }

    pub(super) fn check_subject(
        &self,
        file: &Path,
        node: &NodeId,
        test: &TestLocation,
        expected: &[&PathBuf],
        findings: &mut Vec<RuleFinding>,
    ) {
        if let Some(error) = self.graph.parse_error(file) {
            findings.push(self.unanalyzable(file, &format!("could not analyze test subject: {error}")));
            return;
        }
        let targets = self.graph.dependencies_of_node(node).into_iter().flatten()
            .filter(|(_, kind)| subject_edge(self.layout.options.language, *kind))
            .filter_map(|(node, _)| node.as_file())
            .filter(|target| self.subject_candidate(target));
        let (local, foreign): (Vec<_>, Vec<_>) = targets.partition(|path| self.package(path) == self.package(file));
        if local.is_empty() && !foreign.is_empty() {
            let target = foreign[0];
            let package = self.package(target).unwrap();
            let destination = relative_slash_path(self.root, package);
            findings.push(self.finding(file, 1, &format!("test subject lives in another package; move the test to {destination}"), Some(target)));
        } else if (test.integration && local.is_empty())
            || (!expected.is_empty() && expected.iter().all(|source| !local.contains(&source.as_path())))
        {
            findings.push(self.finding(file, 1, "test must use its corresponding source module", expected.first().map(|path| path.as_path())));
        }
    }
}

fn subject_edge(language: Language, kind: EdgeKind) -> bool {
    match language {
        Language::Rust => kind == EdgeKind::RustUse,
        Language::TypeScript => matches!(kind, EdgeKind::Import | EdgeKind::Require
            | EdgeKind::DynamicImport | EdgeKind::ConditionalDynamicImport
            | EdgeKind::WorkspaceImport | EdgeKind::TypeImport | EdgeKind::WorkspaceTypeImport),
    }
}

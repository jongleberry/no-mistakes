use super::*;

impl Application<'_> {
    pub(super) fn test_location(&self, file: &Path, package: &Path) -> Option<TestLocation> {
        self.layout.test_location(file, package, self.graph.rust_test_facts.explicit_test(file))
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
            .filter(|target| self.layout.handles(target) && self.package(target).is_some_and(|package| {
                !self.layout.auxiliary_integration(target, package, self.graph.rust_test_facts.explicit_test(target))
                    && self.test_location(target, package).is_none()
            }));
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
            | EdgeKind::DynamicImport | EdgeKind::WorkspaceImport),
    }
}

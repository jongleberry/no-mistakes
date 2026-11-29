use super::*;

impl Application<'_> {
    pub(super) fn check_subject(
        &self,
        file: &Path,
        node: &NodeId,
        test: &TestLocation,
        expected: &[&PathBuf],
        findings: &mut Vec<RuleFinding>,
    ) -> Result<()> {
        if let Some(error) = self.graph.parse_error(file) {
            return Err(CheckInputFailure::source(relative_slash_path(self.root, file), error).into());
        }
        let targets = self.graph.dependencies_of_node(node).into_iter().flatten()
            .filter(|(_, kind)| subject_edge(self.layout.options.language, *kind))
            .filter_map(|(node, _)| node.as_file())
            .filter(|target| self.layout.handles(target) && self.package(target).is_some())
            .filter(|target| self.layout.test_location(target, self.package(target).unwrap()).is_none());
        let (local, foreign): (Vec<_>, Vec<_>) = targets.partition(|path| self.package(path) == self.package(file));
        if local.is_empty() && !foreign.is_empty() {
            let target = foreign[0];
            let package = self.package(target).unwrap();
            let destination = relative_slash_path(self.root, package);
            findings.push(self.finding(file, 1, &format!("test subject lives in another package; move the test to {destination}"), Some(target)));
        } else if (test.integration && local.is_empty())
            || (!test.integration && !expected.is_empty() && expected.iter().all(|source| !local.contains(&source.as_path())))
        {
            findings.push(self.finding(file, 1, "test must use its corresponding source module", expected.first().map(|path| path.as_path())));
        }
        Ok(())
    }
}

fn subject_edge(language: Language, kind: EdgeKind) -> bool {
    match language {
        Language::Rust => kind == EdgeKind::RustUse,
        Language::TypeScript => matches!(kind, EdgeKind::Import | EdgeKind::Require
            | EdgeKind::DynamicImport | EdgeKind::WorkspaceImport),
    }
}

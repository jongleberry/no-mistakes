use super::{
    messages, Application, Check, ClassifiedFinding, Direction, FindingKind, FxHashMap, Language,
    NodeId, Path, PathBuf, TestLocation,
};

impl Application<'_> {
    pub(super) fn check_file(
        &self,
        file: &Path,
        tests: &FxHashMap<&Path, TestLocation>,
    ) -> (Vec<PathBuf>, Vec<ClassifiedFinding>) {
        let mut findings = Vec::new();
        if self.layout.options.language == Language::Rust
            && self.graph.rust_test_facts.failed.contains(file)
        {
            return (
                Vec::new(),
                vec![self.unanalyzable(
                    file,
                    FindingKind::SourceParseFailure,
                    messages::SOURCE_PARSE_FAILURE,
                )],
            );
        }
        let test_location = tests.get(file);
        let mut coverage = Vec::new();
        for test in self
            .graph
            .rust_test_facts
            .inline(file)
            .iter()
            .filter(|test| {
                !test_location.is_some_and(|location| location.integration)
                    && self.layout.inline_module(&test.name)
            })
        {
            coverage.push(file.to_path_buf());
            if self.layout.options.checks(Check::Subject) && !test.uses_parent {
                findings.push(self.finding(
                    file,
                    test.line,
                    FindingKind::InlineSubject,
                    messages::INLINE_SUBJECT,
                    None,
                ));
            }
        }
        let Some(test) = test_location else {
            return (coverage, findings);
        };
        let node = NodeId::file(file);
        let expected = self.expected_sources(file, &node, test, tests);
        coverage.extend(expected.iter().map(|source| source.to_path_buf()));
        if expected.is_empty()
            && !test.integration
            && self.layout.options.checks(Check::Location)
            && self.layout.options.direction != Direction::SourceToTest
        {
            findings.push(self.finding(
                file,
                1,
                FindingKind::TestLocation,
                messages::TEST_LOCATION,
                None,
            ));
        }
        if self.layout.options.checks(Check::Subject) {
            self.check_subject(file, &node, test, &expected, &mut findings);
        }
        (coverage, findings)
    }

    pub(super) fn check_export_subject(
        &self,
        file: &Path,
        expected: &[&Path],
        local: &[&Path],
        findings: &mut Vec<ClassifiedFinding>,
    ) -> bool {
        let used = self.graph.used_export_files(file);
        if expected.iter().any(|source| local.contains(source))
            || used
                .iter()
                .flatten()
                .any(|path| expected.contains(&path.as_path()))
        {
            return true;
        }
        if !used.contains(&None)
            && !self
                .graph
                .ambiguous_export_files(file)
                .iter()
                .any(|path| expected.contains(&path.as_path()))
        {
            return false;
        }
        findings.push(self.unanalyzable(
            file,
            FindingKind::SubjectParseFailure,
            "could not determine a unique source for a used export",
        ));
        true
    }

    pub(super) fn test_project_source(&self, package: &Path) -> Option<&Path> {
        if self.layout.options.language == Language::Csharp {
            self.dotnet_subjects.get(package).map(PathBuf::as_path)
        } else {
            None
        }
    }

    pub(super) fn test_location(&self, file: &Path, package: &Path) -> Option<TestLocation> {
        let facts = &self.graph.rust_test_facts;
        self.layout.test_location(
            file,
            package,
            facts.explicit_test(file),
            facts.test_only_module(file),
            self.test_project_source(package),
        )
    }

    pub(super) fn is_test_support(&self, file: &Path) -> bool {
        self.package(file).is_some_and(|package| {
            self.layout
                .is_test_support(file, package, self.test_project_source(package))
        })
    }

    pub(super) fn subject_candidate(&self, file: &Path) -> bool {
        self.layout.handles(file)
            && self.package(file).is_some_and(|package| {
                !self.graph.rust_test_facts.explicit_test_helper(file)
                    && !self.layout.auxiliary_integration(
                        file,
                        package,
                        self.graph.rust_test_facts.explicit_test(file),
                    )
                    && self.test_location(file, package).is_none()
                    && !self.layout.is_test_support(
                        file,
                        package,
                        self.test_project_source(package),
                    )
            })
    }
}

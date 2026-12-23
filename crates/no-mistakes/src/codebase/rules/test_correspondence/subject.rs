use super::{profiles,Application, Path, Language, PathBuf, TestLocation, NodeId, FxHashMap, EdgeKind, ClassifiedFinding, FindingKind, messages, RuleFinding, RULE_ID};
use crate::codebase::ts_source::relative_slash_path;

impl Application<'_> {
    fn test_project_source(&self, package: &Path) -> Option<&Path> {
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
            self.layout.is_test_support(file, package, self.test_project_source(package))
        })
    }

    pub(super) fn subject_candidate(&self, file: &Path) -> bool {
        self.layout.handles(file) && self.package(file).is_some_and(|package| {
            !self.graph.rust_test_facts.explicit_test_helper(file)
                && !self.layout.auxiliary_integration(file, package, self.graph.rust_test_facts.explicit_test(file))
                && self.test_location(file, package).is_none()
                && !self.layout.is_test_support(file, package, self.test_project_source(package))
        })
    }

    pub(super) fn expected_sources<'test>(
        &'test self,
        file: &Path,
        node: &NodeId,
        test: &'test TestLocation,
        tests: &FxHashMap<&Path, TestLocation>,
    ) -> Vec<&'test Path> {
        let attached_to = |node: &NodeId| {
            self.graph.dependents_of_node(node).into_iter().flatten()
                .filter_map(|(parent, kind)| (*kind == EdgeKind::RustMod).then_some(parent))
        };
        let rust_sidecar = self.layout.options.language == Language::Rust && !test.integration;
        let eligible = |source: &Path| {
            self.visible.contains(source)
                && self.same_subject_package(file, source)
                && if self.inventory.contains(source) {
                    !tests.contains_key(source)
                } else {
                    self.subject_candidate(source)
                }
        };
        let mut expected: Vec<_> = test.expected.iter().filter(|source| eligible(source)).filter(|source| {
            !rust_sidecar || attached_to(node).any(|parent| {
                parent.as_file() == Some(source)
                    || attached_to(&NodeId::file(source)).any(|source_parent| source_parent == parent)
            })
        }).map(PathBuf::as_path).collect();
        if expected.is_empty() {
            expected.extend(test.attached_sources.iter().filter(|source| eligible(source))
                .filter(|source| attached_to(node).any(|parent| parent.as_file() == Some(source))).map(PathBuf::as_path));
        }
        if expected.is_empty() && rust_sidecar && test.rust_child {
            expected.extend(attached_to(node)
                .filter_map(|parent| parent.as_file())
                .filter(|source| eligible(source))
                .filter(|source| {
                    source.parent().zip(source.file_stem()).is_some_and(|(directory, stem)| {
                        file.starts_with(if stem == "mod" {
                            directory.to_path_buf()
                        } else {
                            directory.join(stem)
                        })
                    })
                }));
        }
        expected
    }

    pub(super) fn missing_test(&self, file: &Path) -> String {
        let (problem, fix) = (messages::SOURCE_LOCATION, messages::SOURCE_LOCATION_FIX);
        match self.package(file).and_then(|package| self.layout.suggested_test(file, package)) {
            Some(test) => format!("{problem}{fix}, for example {}", relative_slash_path(self.root, &test)),
            None => format!("{problem}{fix}, or exclude the file"),
        }
    }

    pub(super) fn check_subject(
        &self,
        file: &Path,
        node: &NodeId,
        test: &TestLocation,
        expected: &[&Path],
        findings: &mut Vec<ClassifiedFinding>,
    ) {
        if let Some(error) = self.graph.parse_error(file) {
            findings.push(self.unanalyzable(
                file,
                FindingKind::SubjectParseFailure,
                &format!("{}{error}", messages::SUBJECT_PARSE_FAILURE),
            ));
            return;
        }
        let targets = self.graph.dependencies_of_node(node).into_iter().flatten()
            .filter(|(_, kind)| subject_edge(self.layout.options.language, *kind))
            .filter_map(|(node, _)| node.as_file())
            .filter(|target| self.subject_candidate(target));
        let (local, mut foreign): (Vec<_>, Vec<_>) = targets.partition(|path| self.same_subject_package(file, path));
        // The first target is a key in saved baselines, so it must not change
        // when more names resolve. The other links already prove the finding.
        foreign.retain(|target| !self.graph.rust_test_facts.only_by_name(file, target));
        let local_rust_parent = self.layout.options.language == Language::Rust
            && !test.integration
            && self.has_local_rust_parent_subject(file, node);
        if local.is_empty() && !foreign.is_empty() && !local_rust_parent {
            let target = foreign[0];
            let destination = relative_slash_path(self.root, self.subject_package(self.package(target).unwrap(), target));
            findings.push(self.finding(
                file,
                1,
                FindingKind::ForeignSubject,
                &format!("{}{destination}", messages::FOREIGN_SUBJECT),
                Some(target),
            ));
        } else if (test.integration && local.is_empty())
            || (!expected.is_empty() && expected.iter().all(|source| !local.contains(source)))
        {
            findings.push(self.finding(
                file,
                1,
                FindingKind::TestSubject,
                messages::TEST_SUBJECT,
                expected.first().copied(),
            ));
        }
    }

    fn has_local_rust_parent_subject(&self, file: &Path, node: &NodeId) -> bool {
        let (mut seen, mut stack) = (crate::fx::fx_set(), vec![node.clone()]);
        while let Some(curr) = stack.pop() {
            let mod_parents = self.graph.dependents_of_node(&curr).into_iter().flatten()
                .filter(|(_, kind)| *kind == EdgeKind::RustMod)
                .filter_map(|(parent, _)| parent.as_file());
            let inc_parents = curr.as_file().into_iter()
                .flat_map(|p| self.graph.rust_test_facts.include_parents(p).iter().map(PathBuf::as_path));
            for path in mod_parents.chain(inc_parents) {
                if !self.same_subject_package(file, path) || !seen.insert(path) { continue; }
                if self.subject_candidate(path) { return true; }
                stack.push(NodeId::file(path));
            }
        }
        false
    }

    pub(super) fn same_subject_package(&self, file: &Path, target: &Path) -> bool {
        self.package(file).zip(self.package(target)).is_some_and(|(left, right)| {
            self.subject_package(left, file) == self.subject_package(right, target)
                || (self.layout.options.language == Language::Csharp
                    && self.dotnet_subjects.get(left).is_some_and(|source| source == right))
        })
    }

    fn subject_package<'a>(&self, root: &'a Path, file: &'a Path) -> &'a Path {
        if self.layout.options.language == Language::Go { file.parent().unwrap_or(root) } else { root }
    }
}

fn subject_edge(language: Language, kind: EdgeKind) -> bool {
    match language {
        Language::Rust => kind == EdgeKind::RustUse,
        Language::TypeScript => matches!(kind, EdgeKind::Import | EdgeKind::Require
            | EdgeKind::DynamicImport | EdgeKind::ConditionalDynamicImport
            | EdgeKind::WorkspaceImport | EdgeKind::TypeImport | EdgeKind::WorkspaceTypeImport),
        _ => profiles::frontend_edges(language).is_some_and(|edges| edges.contains(&kind)),
    }
}

impl Application<'_> {
    pub(super) fn unanalyzable(&self, file: &Path, kind: FindingKind, message: &str) -> ClassifiedFinding {
        let mut entry = self.finding(file, 1, kind, message, None);
        entry.finding.target = Some("unanalyzable".to_owned());
        entry
    }

    pub(super) fn finding(&self, file: &Path, line: usize, kind: FindingKind, message: &str, target: Option<&Path>) -> ClassifiedFinding {
        let file = relative_slash_path(self.root, file);
        ClassifiedFinding {
            kind,
            finding: RuleFinding {
                rule: RULE_ID.to_owned(),
                message: format!("{file}: {message}"),
                file,
                line,
                import: None,
                target: target.map(|target| relative_slash_path(self.root, target)),
                causes: Vec::new(),
                uncovered_lines: Vec::new(),
            },
        }
    }
}

use super::{
    finding::subject_edge, messages, Application, ClassifiedFinding, EdgeKind, FindingKind,
    FxHashMap, Language, NodeId, Path, PathBuf, TestLocation,
};
use no_mistakes_core::codebase::ts_source::relative_slash_path;

impl Application<'_> {
    pub(super) fn expected_sources<'test>(
        &'test self,
        file: &Path,
        node: &NodeId,
        test: &'test TestLocation,
        tests: &FxHashMap<&Path, TestLocation>,
    ) -> Vec<&'test Path> {
        let attached_to = |node: &NodeId| {
            self.graph
                .dependents_of_node(node)
                .into_iter()
                .flatten()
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
        let mut expected: Vec<_> = test
            .expected
            .iter()
            .filter(|source| eligible(source))
            .filter(|source| {
                !rust_sidecar
                    || attached_to(node).any(|parent| {
                        parent.as_file() == Some(source)
                            || attached_to(&NodeId::file(source))
                                .any(|source_parent| source_parent == parent)
                    })
            })
            .map(PathBuf::as_path)
            .collect();
        if expected.is_empty() {
            expected.extend(
                test.attached_sources
                    .iter()
                    .filter(|source| eligible(source))
                    .filter(|source| {
                        attached_to(node).any(|parent| parent.as_file() == Some(source))
                    })
                    .map(PathBuf::as_path),
            );
        }
        if expected.is_empty() && rust_sidecar && test.rust_child {
            expected.extend(
                attached_to(node)
                    .filter_map(|parent| parent.as_file())
                    .filter(|source| eligible(source))
                    .filter(|source| {
                        source
                            .parent()
                            .zip(source.file_stem())
                            .is_some_and(|(directory, stem)| {
                                file.starts_with(if stem == "mod" {
                                    directory.to_path_buf()
                                } else {
                                    directory.join(stem)
                                })
                            })
                    }),
            );
        }
        expected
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
        let implicit = self.graph.implicit_initializers.get(file);
        let targets = self
            .graph
            .dependencies_of_node(node)
            .into_iter()
            .flatten()
            .filter(|(_, kind)| subject_edge(self.layout.options.language, **kind))
            .filter_map(|(node, _)| node.as_file())
            .filter(|target| {
                !implicit.is_some_and(|set| set.contains(*target))
                    && self.subject_candidate(target)
                    && !self.graph.go_only_shares_folder(file, target)
            });
        let (local, mut foreign): (Vec<_>, Vec<_>) =
            targets.partition(|path| self.same_subject_package(file, path));
        if self.layout.options.language == Language::TypeScript
            && !expected.is_empty()
            && self.check_export_subject(file, expected, &local, findings)
        {
            return;
        }
        // The first target is a key in saved baselines, so it must not change
        // when more names resolve. The other links already prove the finding.
        foreign.retain(|target| !self.graph.rust_test_facts.only_by_name(file, target));
        let local_rust_parent = self.layout.options.language == Language::Rust
            && !test.integration
            && self.has_local_rust_parent_subject(file, node);
        if local.is_empty() && !foreign.is_empty() && !local_rust_parent {
            let target = foreign[0];
            let destination = relative_slash_path(
                self.root,
                self.subject_package(self.package(target).unwrap(), target),
            );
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
        let (mut seen, mut stack) = (no_mistakes_ts_facts::fx::fx_set(), vec![node.clone()]);
        while let Some(curr) = stack.pop() {
            let mod_parents = self
                .graph
                .dependents_of_node(&curr)
                .into_iter()
                .flatten()
                .filter(|(_, kind)| **kind == EdgeKind::RustMod)
                .filter_map(|(parent, _)| parent.as_file());
            let inc_parents = curr.as_file().into_iter().flat_map(|p| {
                self.graph
                    .rust_test_facts
                    .include_parents(p)
                    .iter()
                    .map(PathBuf::as_path)
            });
            for path in mod_parents.chain(inc_parents) {
                if !self.same_subject_package(file, path) || !seen.insert(path) {
                    continue;
                }
                if self.subject_candidate(path) {
                    return true;
                }
                stack.push(NodeId::file(path));
            }
        }
        false
    }

    pub(super) fn same_subject_package(&self, file: &Path, target: &Path) -> bool {
        self.package(file)
            .zip(self.package(target))
            .is_some_and(|(left, right)| {
                self.subject_package(left, file) == self.subject_package(right, target)
                    || (self.layout.options.language == Language::Csharp
                        && self
                            .dotnet_subjects
                            .get(left)
                            .is_some_and(|source| source == right))
            })
    }

    fn subject_package<'a>(&self, root: &'a Path, file: &'a Path) -> &'a Path {
        if self.layout.options.language == Language::Go {
            file.parent().unwrap_or(root)
        } else {
            root
        }
    }
}

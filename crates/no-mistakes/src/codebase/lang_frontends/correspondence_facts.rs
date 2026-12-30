use super::facts::{KotlinSymbols, SubjectSymbols};
use super::CollectedLangFacts;
use crate::codebase::ts_source::SourceStore;
use no_mistakes_rule_kernel::source_access::reread_source;
use rayon::prelude::*;
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

#[derive(Default)]
pub(crate) struct CorrespondenceFacts {
    subjects: BTreeMap<PathBuf, SubjectSymbols>,
    php_declarations: BTreeMap<Option<String>, BTreeSet<String>>,
    kotlin: BTreeMap<PathBuf, KotlinSymbols>,
}

impl CorrespondenceFacts {
    pub(super) fn collect(facts: &CollectedLangFacts, sources: &SourceStore) -> Self {
        let files: Vec<_> = [&facts.java, &facts.kotlin]
            .into_iter()
            .flat_map(|facts| facts.files.keys())
            .collect();
        let parsed: Vec<_> = files
            .par_iter()
            .filter_map(|path| {
                let extension = path.extension()?.to_str()?;
                if !matches!(extension, "java" | "kt") {
                    return None;
                }
                let source = reread_source(sources, path)?;
                #[cfg(any(test, feature = "test-support"))]
                crate::ast::record_parse_path(path);
                let subject = match extension {
                    "java" => super::correspondence_symbols::java(&source),
                    _ => None,
                };
                let kotlin = (extension == "kt")
                    .then(|| super::kotlin::collect_correspondence_symbols(&source))
                    .flatten();
                Some(((*path).clone(), subject, kotlin))
            })
            .collect();
        // Go names come from the tree the fact pass already parsed.
        let mut result = Self::php_only(facts);
        for (path, file) in &facts.go.files {
            if let Some(names) = file.go_names.as_deref() {
                result.subjects.insert(path.clone(), names.clone());
            }
        }
        for (path, subject, kotlin) in parsed {
            if let Some(subject) = subject {
                result.subjects.insert(path.clone(), subject);
            }
            if let Some(kotlin) = kotlin {
                result.kotlin.insert(path, kotlin);
            }
        }
        result
    }

    pub(super) fn php_only(facts: &CollectedLangFacts) -> Self {
        let mut result = Self::default();
        for (path, file) in &facts.php.files {
            if let Some(names) = file.php_names.as_deref() {
                result
                    .php_declarations
                    .entry(file.package.clone())
                    .or_default()
                    .extend(names.declarations.iter().cloned());
                result.subjects.insert(path.clone(), names.clone());
            }
        }
        result.link_phpunit_mocks(facts);
        result
    }

    /// Follow only unambiguous local subclasses of PHPUnit TestCase.
    fn link_phpunit_mocks(&mut self, facts: &CollectedLangFacts) {
        let mut parents = BTreeMap::new();
        for (path, file) in &facts.php.files {
            if let Some(subject) = self.subjects.get(path) {
                for class in &subject.php_classes {
                    parents
                        .entry((&file.package, class.name.clone()))
                        .and_modify(|entry| *entry = None)
                        .or_insert_with(|| Some(class.parent.clone()));
                }
            }
        }
        for (path, file) in &facts.php.files {
            let Some(subject) = self.subjects.get_mut(path) else {
                continue;
            };
            for class in std::mem::take(&mut subject.php_classes) {
                if class.mocks.is_empty() {
                    continue;
                }
                let mut parent = class.parent;
                let mut seen = std::collections::BTreeSet::new();
                while seen.insert(parent.clone()) {
                    if parent == "phpunit.framework.testcase" {
                        subject.references.extend(class.mocks);
                        break;
                    }
                    let Some(Some(next)) = parents.get(&(&file.package, parent)) else {
                        break;
                    };
                    parent = next.clone();
                }
            }
        }
    }

    pub(crate) fn php_declares(&self, package: &Option<String>, name: &str) -> bool {
        self.php_declarations
            .get(package)
            .is_some_and(|names| names.contains(name))
    }

    pub(crate) fn subject(&self, path: &Path) -> Option<&SubjectSymbols> {
        self.subjects.get(path)
    }
    pub(crate) fn kotlin(&self, path: &Path) -> Option<&KotlinSymbols> {
        self.kotlin.get(path)
    }
}

#[cfg(all(test, any(nm_shard_all, nm_shard_2)))]
#[path = "correspondence_facts_tests.rs"]
mod tests;

impl CollectedLangFacts {
    pub(crate) fn php_subjects(&self) -> &CorrespondenceFacts {
        self.correspondence.get().unwrap_or_else(|| {
            self.php_subjects
                .get_or_init(|| CorrespondenceFacts::php_only(self))
        })
    }

    pub(crate) fn correspondence(&self, sources: &SourceStore) -> &CorrespondenceFacts {
        self.correspondence
            .get_or_init(|| CorrespondenceFacts::collect(self, sources))
    }
}

#[path = "kotlin_extension_users.rs"]
mod extension_users;
use super::facts::{KotlinSymbols, SubjectSymbols};
use super::jvm::JvmSymbols;
use super::{CollectedLangFacts, LangFileFacts};
use crate::codebase::ts_source::SourceStore;
use no_mistakes_rule_kernel::source_access::reread_source;
use rayon::prelude::*;
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::Arc;
#[derive(Default)]
pub(crate) struct CorrespondenceFacts {
    possible: std::sync::OnceLock<BTreeMap<PathBuf, BTreeSet<PathBuf>>>,
    subjects: BTreeMap<PathBuf, SubjectSymbols>,
    php_declarations: BTreeMap<Option<String>, BTreeSet<String>>,
    java: BTreeMap<PathBuf, Arc<SubjectSymbols>>,
    kotlin: BTreeMap<PathBuf, Arc<KotlinSymbols>>,
}
impl CorrespondenceFacts {
    pub(super) fn collect(facts: &CollectedLangFacts, sources: &SourceStore) -> Self {
        // Go names come from the tree the fact pass already parsed.
        let mut result = Self::php_only(facts);
        for (path, file) in &facts.go.files {
            if let Some(names) = file.go_names.as_deref() {
                result.subjects.insert(path.clone(), names.clone());
            }
        }
        result.add_jvm(facts, sources, |_| true);
        result
    }

    pub(crate) fn siblings(
        facts: &CollectedLangFacts,
        sources: &SourceStore,
        target: &LangFileFacts,
    ) -> Self {
        let mut result = Self::default();
        let target_namespace = target.jvm_namespace();
        let kotlin_namespace = if target.path.extension().is_some_and(|ext| ext == "kt") {
            match symbols(target, sources) {
                Some(JvmSymbols::Kotlin(kt)) => Some(kt.namespace.as_str()),
                _ => target_namespace,
            }
        } else {
            target_namespace
        };
        result.add_jvm(facts, sources, |file| {
            if file.package.is_some() && file.package != target.package {
                return false;
            }
            let hint = file.jvm.as_ref().and_then(|jvm| jvm.namespace.as_deref());
            if file.path.extension().is_some_and(|ext| ext == "java") {
                file.jvm_namespace()
                    .is_some_and(|ns| Some(ns) == target_namespace)
            } else {
                hint.is_none() || hint == kotlin_namespace || file.path == target.path
            }
        });
        result
    }

    fn add_jvm(
        &mut self,
        facts: &CollectedLangFacts,
        sources: &SourceStore,
        include: impl Fn(&LangFileFacts) -> bool,
    ) {
        let files: Vec<_> = facts
            .java
            .files
            .values()
            .chain(facts.kotlin.files.values())
            .filter(|file| include(file))
            .collect();
        let parsed: Vec<_> = files
            .par_iter()
            .filter_map(|file| Some((&file.path, symbols(file, sources)?)))
            .collect();
        for (path, names) in parsed {
            match names {
                JvmSymbols::Java(names) => {
                    self.java.insert(path.clone(), Arc::clone(names));
                }
                JvmSymbols::Kotlin(names) => {
                    self.kotlin.insert(path.clone(), Arc::clone(names));
                }
            }
        }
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
        #[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
        if let Some(observer) = crate::diagnostics::current() {
            observer.increment("graph.subject_lookups", 1);
        }
        self.subjects
            .get(path)
            .or_else(|| self.java.get(path).map(Arc::as_ref))
    }
    pub(crate) fn kotlin(&self, path: &Path) -> Option<&KotlinSymbols> {
        self.kotlin.get(path).map(Arc::as_ref)
    }
}

fn symbols<'a>(file: &'a LangFileFacts, sources: &SourceStore) -> Option<&'a JvmSymbols> {
    let path = &file.path;
    file.jvm
        .as_ref()?
        .symbols
        .get_or_init(|| {
            let source = reread_source(sources, path)?;
            #[cfg(any(test, feature = "test-support"))]
            crate::ast::record_parse_path(path);
            match path.extension()?.to_str()? {
                "java" => Some(JvmSymbols::Java(Arc::new(
                    super::correspondence_symbols::java(&source)?,
                ))),
                "kt" => Some(JvmSymbols::Kotlin(Arc::new(
                    super::kotlin::collect_correspondence_symbols(&source)?,
                ))),
                _ => None,
            }
        })
        .as_ref()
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

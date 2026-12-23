use super::facts::{KotlinSymbols, SubjectSymbols};
use super::CollectedLangFacts;
use crate::codebase::ts_source::SourceStore;
use no_mistakes_rule_kernel::source_access::reread_source;
use rayon::prelude::*;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

#[derive(Default)]
pub(crate) struct CorrespondenceFacts {
    subjects: BTreeMap<PathBuf, SubjectSymbols>,
    kotlin: BTreeMap<PathBuf, KotlinSymbols>,
}

impl CorrespondenceFacts {
    pub(super) fn collect(facts: &CollectedLangFacts, sources: &SourceStore) -> Self {
        let files: Vec<_> = [&facts.go, &facts.php, &facts.java, &facts.kotlin]
            .into_iter()
            .flat_map(|facts| facts.files.keys())
            .collect();
        let parsed: Vec<_> = files
            .par_iter()
            .filter_map(|path| {
                let extension = path.extension()?.to_str()?;
                if !matches!(extension, "go" | "php" | "java" | "kt") {
                    return None;
                }
                let source = reread_source(sources, path)?;
                let subject = match extension {
                    "go" => super::correspondence_symbols::go(&source),
                    "php" => super::correspondence_symbols::php(&source),
                    "java" => super::correspondence_symbols::java(&source),
                    _ => None,
                };
                let kotlin = (extension == "kt")
                    .then(|| super::kotlin::collect_correspondence_symbols(&source))
                    .flatten();
                Some(((*path).clone(), subject, kotlin))
            })
            .collect();
        let mut result = Self::default();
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

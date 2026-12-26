use super::super::extract_model::{
    FileFacts, JobOptionEvidence, JobOptionSite, LocalQueue, ProducerBinding, QueueDefaultOptions,
};
use crate::class_fields::FIELD_ID;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

enum IndexedDefaults {
    Single(JobOptionEvidence),
    Ambiguous,
}

type ByQueue = HashMap<(PathBuf, String), IndexedDefaults>;

pub(super) struct DefaultsIndex {
    by_file_queue: ByQueue,
    by_declaration: HashMap<(PathBuf, u32), JobOptionEvidence>,
    /// Defaults of constructed queues whose name did not resolve.
    unnamed: HashMap<(PathBuf, u32), JobOptionEvidence>,
    /// The same for configured factories, which retention does not judge.
    unnamed_factories: HashMap<(PathBuf, u32), JobOptionEvidence>,
    /// Class fields known to be queues without a resolved construction.
    unresolved_fields: HashSet<(PathBuf, u32)>,
}

impl DefaultsIndex {
    pub(super) fn has_unresolved_queue(&self, path: &Path, site: &JobOptionSite) -> bool {
        matches!(site.binding, Some(ProducerBinding::Local(declaration))
            if self.unnamed.contains_key(&(path.to_path_buf(), declaration))
                || self.unresolved_fields.contains(&(path.to_path_buf(), declaration)))
    }

    /// The defaults of the unnamed queue behind the site's receiver. `None`
    /// when the receiver is not known to be a queue, or its name is known.
    pub(super) fn unnamed_queue(&self, site: &JobOptionSite) -> Option<&JobOptionEvidence> {
        let declared = site.unnamed_queue.as_ref()?;
        let constructed = self.unnamed.get(declared);
        constructed.or_else(|| self.unnamed_factories.get(declared))
    }

    pub(super) fn has_multiple_in_file(&self, file: &Path, name: &str) -> bool {
        matches!(
            self.by_file_queue
                .get(&(file.to_path_buf(), name.to_string())),
            Some(IndexedDefaults::Ambiguous)
        )
    }

    pub(super) fn lookup_evidence(
        &self,
        site: &JobOptionSite,
    ) -> Option<Result<&JobOptionEvidence, ()>> {
        let file = site.queue_file.as_ref()?;
        if let Some(declaration) = site.declaration {
            if let Some(evidence) = self.by_declaration.get(&(file.clone(), declaration)) {
                return Some(Ok(evidence));
            }
        }
        let name = site.queue_name.as_ref()?;
        match self.by_file_queue.get(&(file.clone(), name.clone()))? {
            IndexedDefaults::Single(evidence) => Some(Ok(evidence)),
            IndexedDefaults::Ambiguous => Some(Err(())),
        }
    }
}

pub(super) fn resolved_default_queue_name(
    file: &FileFacts,
    defaults: &QueueDefaultOptions,
) -> Option<String> {
    defaults.queue_name.clone().or_else(|| {
        let LocalQueue::Known(name) = file.queue_declarations.get(&defaults.declaration)? else {
            return None;
        };
        Some(name.clone())
    })
}

/// The defaults of a queue, with those that the body of its factory sets.
pub(super) fn resolved_evidence<'a>(
    file: &'a FileFacts,
    defaults: &'a QueueDefaultOptions,
) -> &'a JobOptionEvidence {
    file.factory_defaults
        .resolved
        .get(&defaults.declaration)
        .unwrap_or(&defaults.evidence)
}

pub(super) fn index_defaults(facts: &HashMap<PathBuf, FileFacts>) -> DefaultsIndex {
    let mut by_file_queue = ByQueue::new();
    let mut by_file_field_queue = ByQueue::new();
    let mut by_declaration: HashMap<(PathBuf, u32), JobOptionEvidence> = HashMap::new();
    let mut unnamed: HashMap<(PathBuf, u32), JobOptionEvidence> = HashMap::new();
    let mut unnamed_factories: HashMap<(PathBuf, u32), JobOptionEvidence> = HashMap::new();
    let mut unresolved_fields: HashSet<(PathBuf, u32)> = HashSet::new();
    for (path, file) in facts {
        for &declaration in &file.class_fields.unresolved {
            unresolved_fields.insert((path.clone(), declaration));
        }
        for (declaration, evidence) in &file.unnamed_factory_queues {
            let evidence = file
                .factory_defaults
                .resolved
                .get(declaration)
                .unwrap_or(evidence);
            unnamed_factories.insert((path.clone(), *declaration), evidence.clone());
        }
        for defaults in &file.queue_defaults {
            let declared = (path.clone(), defaults.declaration);
            let evidence = resolved_evidence(file, defaults);
            let Some(name) = resolved_default_queue_name(file, defaults) else {
                unnamed.insert(declared, evidence.clone());
                continue;
            };
            by_declaration.insert(declared, evidence.clone());
            let by_name = if defaults.declaration & FIELD_ID == 0 {
                &mut by_file_queue
            } else {
                &mut by_file_field_queue
            };
            by_name
                .entry((path.clone(), name))
                .and_modify(|existing| *existing = IndexedDefaults::Ambiguous)
                .or_insert_with(|| IndexedDefaults::Single(evidence.clone()));
        }
    }
    // A field's queue never makes the defaults of a variable's queue ambiguous.
    for (key, defaults) in by_file_field_queue {
        by_file_queue.entry(key).or_insert(defaults);
    }
    DefaultsIndex {
        by_file_queue,
        by_declaration,
        unnamed,
        unnamed_factories,
        unresolved_fields,
    }
}

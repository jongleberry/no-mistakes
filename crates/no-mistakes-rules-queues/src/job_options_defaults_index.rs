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
    unresolved_declarations: HashMap<PathBuf, HashSet<u32>>,
}

impl DefaultsIndex {
    pub(super) fn has_unresolved_queue(&self, path: &Path, site: &JobOptionSite) -> bool {
        matches!(site.binding, Some(ProducerBinding::Local(declaration))
            if self
                .unresolved_declarations
                .get(path)
                .is_some_and(|declarations| declarations.contains(&declaration)))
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

pub(super) fn index_defaults(facts: &HashMap<PathBuf, FileFacts>) -> DefaultsIndex {
    let mut by_file_queue = ByQueue::new();
    let mut by_file_field_queue = ByQueue::new();
    let mut by_declaration: HashMap<(PathBuf, u32), JobOptionEvidence> = HashMap::new();
    let mut unresolved_declarations: HashMap<PathBuf, HashSet<u32>> = HashMap::new();
    for (path, file) in facts {
        if !file.class_fields.unresolved.is_empty() {
            unresolved_declarations
                .entry(path.clone())
                .or_default()
                .extend(&file.class_fields.unresolved);
        }
        for defaults in &file.queue_defaults {
            let Some(name) = resolved_default_queue_name(file, defaults) else {
                unresolved_declarations
                    .entry(path.clone())
                    .or_default()
                    .insert(defaults.declaration);
                continue;
            };
            by_declaration.insert(
                (path.clone(), defaults.declaration),
                defaults.evidence.clone(),
            );
            let by_name = if defaults.declaration & FIELD_ID == 0 {
                &mut by_file_queue
            } else {
                &mut by_file_field_queue
            };
            by_name
                .entry((path.clone(), name))
                .and_modify(|existing| *existing = IndexedDefaults::Ambiguous)
                .or_insert_with(|| IndexedDefaults::Single(defaults.evidence.clone()));
        }
    }
    // A field's queue never makes the defaults of a variable's queue ambiguous.
    for (key, defaults) in by_file_field_queue {
        by_file_queue.entry(key).or_insert(defaults);
    }
    DefaultsIndex {
        by_file_queue,
        by_declaration,
        unresolved_declarations,
    }
}

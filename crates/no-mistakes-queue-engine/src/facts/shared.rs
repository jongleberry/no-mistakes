use super::{FileData, RequiredJobOptions, UnboundedRetentionPolicy};
use std::ops::{Deref, DerefMut};
use std::sync::Arc;

/// Resolution stamps policies on every file. Keep them outside the shared
/// payload so only files with actual resolution edits need a private copy.
#[derive(Debug, Default, Clone)]
pub struct FileFacts {
    data: Arc<FileData>,
    pub required_job_options: Option<RequiredJobOptions>,
    pub unbounded_job_retention: Option<UnboundedRetentionPolicy>,
    pub job_state_as_record:
        Option<no_mistakes_rule_kernel::config::queues::JobStateAsRecordConfig>,
}

impl FileFacts {
    pub fn defines_sender_factory(&self) -> bool {
        self.returned.has_definitions()
    }
}

impl Deref for FileFacts {
    type Target = FileData;

    fn deref(&self) -> &FileData {
        &self.data
    }
}

impl DerefMut for FileFacts {
    fn deref_mut(&mut self) -> &mut FileData {
        Arc::make_mut(&mut self.data)
    }
}

impl From<FileData> for FileFacts {
    fn from(data: FileData) -> Self {
        Self {
            data: Arc::new(data),
            required_job_options: None,
            unbounded_job_retention: None,
            job_state_as_record: None,
        }
    }
}

impl FileData {
    // The visitor needs fast lookups for every identifier. Once it finishes,
    // sender calls and resolution can share the same import records. Keep a
    // separate entry when a local alias overrides an import of the same name.
    pub(crate) fn compact_imports(
        &mut self,
        slots: &no_mistakes_ts_facts::fx::FxHashMap<&str, usize>,
    ) {
        self.imports.shrink_to_fit();
        self.string_imports.retain(|local, (source, imported)| {
            imported == "default"
                || slots
                    .get(local.as_str())
                    .map(|&slot| &self.imports[slot])
                    .is_none_or(|i| i.source != *source || i.imported != *imported)
        });
        self.string_imports.shrink_to_fit();
    }

    pub(crate) fn named_import_or_reexport(&self, local: &str) -> Option<(&str, &str)> {
        if let Some((source, imported)) = self.string_imports.get(local) {
            return Some((source, imported));
        }
        // Default imports are handled separately by the queue resolver.
        // A named import of "default" retained its explicit entry above.
        if let Some(import) = self
            .imports
            .iter()
            .find(|i| i.local == local && i.imported != "default")
        {
            return Some((&import.source, &import.imported));
        }
        self.export_from
            .get(local)
            .map(|(s, i)| (s.as_str(), i.as_str()))
    }
}

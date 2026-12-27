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

use super::{BTreeMap, ParsedRunnerConfigs, PathBuf, RunnerConfigFileFacts};

impl ParsedRunnerConfigs {
    #[doc(hidden)]
    pub fn file_facts(&self) -> &BTreeMap<PathBuf, RunnerConfigFileFacts> {
        &self.files
    }
}

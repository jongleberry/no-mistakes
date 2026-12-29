use super::VitestConfig;
use anyhow::{ensure, Result};
use no_mistakes_invocation::RepoPath;
use std::path::Path;

impl VitestConfig {
    pub(crate) fn validate_directories(&mut self, root: &Path) -> Result<()> {
        if self.working_directories.is_empty() {
            return Ok(());
        }
        let root = root.canonicalize()?;
        let configs = self
            .configs
            .as_ref()
            .map(|paths| paths.values())
            .unwrap_or_default();
        for (key, value) in std::mem::take(&mut self.working_directories) {
            let field = format!("tests.vitest.workingDirectories[{key:?}]");
            ensure!(
                configs.contains(&key),
                "{field}: use a path listed in tests.vitest.configs"
            );
            let directory = root.join(&value);
            let resolved = directory.canonicalize().unwrap_or_default();
            ensure!(!value.trim().is_empty() && !RepoPath::is_portably_absolute(&value)
                && resolved.is_dir() && resolved.starts_with(&root),
                "{field}: {value:?} must be an existing directory inside the repository root. Set a root-relative directory or remove this entry to run from the root.");
            let cwd = RepoPath::relative_os_display(&root, &resolved);
            let config = RepoPath::relative_os_display(&root, &root.join(&key));
            ensure!(
                self.working_directories
                    .insert(config, if cwd.is_empty() { ".".into() } else { cwd })
                    .is_none(),
                "{field}: specify each config only once"
            );
        }
        Ok(())
    }
}

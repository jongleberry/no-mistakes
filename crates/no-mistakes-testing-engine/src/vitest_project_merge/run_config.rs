use super::ConfigProject;

/// A project read through another configuration file.
#[derive(Debug, Clone)]
pub enum RunConfig {
    /// Start Jest with the listing file when the child itself declares projects.
    LaunchWith(String),
    /// Keep the original command while tracking the other file it depends on.
    AlsoReads(String),
}

impl<W, S, D, P> ConfigProject<W, S, D, P> {
    /// The config that a runner command names.
    pub fn command_config(&self) -> Option<&str> {
        match &self.run_config {
            Some(RunConfig::LaunchWith(path)) => Some(path),
            _ => self.config.as_deref(),
        }
    }

    /// The other member of a listing/project pair, independent of command spelling.
    pub fn additional_config(&self) -> Option<&str> {
        match &self.run_config {
            Some(RunConfig::LaunchWith(_)) => self.config.as_deref(),
            Some(RunConfig::AlsoReads(path)) => Some(path),
            None => None,
        }
    }

    /// Patterns whose tests certainly belong to this project.
    pub fn proven_include(&self) -> Vec<String> {
        let mut patterns = self.include.clone();
        patterns.retain(|pattern| !self.unproven_include.contains(pattern));
        patterns
    }

    /// Every pattern whose tests can belong to this project.
    pub fn possible_include(&self) -> Vec<String> {
        let mut patterns = self.proven_include();
        patterns.extend(self.unproven_include.iter().cloned());
        patterns
    }
}

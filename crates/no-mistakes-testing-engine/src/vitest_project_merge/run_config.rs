use super::ConfigProject;

/// A project read through another configuration file.
#[derive(Debug, Clone)]
pub enum RunConfig {
    /// Start Jest with the listing file when the child itself declares projects.
    LaunchWith(String),
    /// Keep the original command while tracking the other file it depends on.
    AlsoReads(String),
    /// Keep the original command while tracking base configs merged into it.
    AlsoReadsImported(Vec<String>),
    /// Track both a listing file and base configs merged into this config.
    WithImported {
        listing: Box<RunConfig>,
        imported: Vec<String>,
    },
}

impl RunConfig {
    /// Attach imported base config paths without replacing a listing relation.
    pub fn with_imported(existing: Option<Self>, imported: Vec<String>) -> Option<Self> {
        if imported.is_empty() {
            return existing;
        }
        let extend_unique = |target: &mut Vec<String>, extra: Vec<String>| {
            for path in extra {
                if !target.contains(&path) {
                    target.push(path);
                }
            }
        };
        match existing {
            None => {
                let mut deduped = Vec::new();
                extend_unique(&mut deduped, imported);
                Some(Self::AlsoReadsImported(deduped))
            }
            Some(Self::AlsoReadsImported(mut prev)) => {
                extend_unique(&mut prev, imported);
                Some(Self::AlsoReadsImported(prev))
            }
            Some(Self::WithImported {
                listing,
                imported: mut prev,
            }) => {
                extend_unique(&mut prev, imported);
                Some(Self::WithImported {
                    listing,
                    imported: prev,
                })
            }
            Some(listing) => {
                let mut deduped = Vec::new();
                extend_unique(&mut deduped, imported);
                Some(Self::WithImported {
                    listing: Box::new(listing),
                    imported: deduped,
                })
            }
        }
    }

    /// Imported base config paths merged into this config (not runnable listing files).
    pub fn imported_configs(&self) -> &[String] {
        match self {
            Self::AlsoReadsImported(paths)
            | Self::WithImported {
                imported: paths, ..
            } => paths,
            Self::LaunchWith(_) | Self::AlsoReads(_) => &[],
        }
    }

    fn listing(&self) -> Option<&Self> {
        match self {
            Self::LaunchWith(_) | Self::AlsoReads(_) => Some(self),
            Self::WithImported { listing, .. } => Some(listing.as_ref()),
            Self::AlsoReadsImported(_) => None,
        }
    }
}

impl<W, S, D, P> ConfigProject<W, S, D, P> {
    /// The config that a runner command names.
    pub fn command_config(&self) -> Option<&str> {
        match self.run_config.as_ref().and_then(RunConfig::listing) {
            Some(RunConfig::LaunchWith(path)) => Some(path),
            _ => self.config.as_deref(),
        }
    }

    /// The other member of a listing/project pair, independent of command spelling.
    pub fn additional_config(&self) -> Option<&str> {
        match self.run_config.as_ref().and_then(RunConfig::listing) {
            Some(RunConfig::LaunchWith(_)) => self.config.as_deref(),
            Some(RunConfig::AlsoReads(path)) => Some(path),
            _ => None,
        }
    }

    /// Every additional config file this project depends on, including imported base configs.
    pub fn additional_configs(&self) -> Vec<&str> {
        let mut out = Vec::new();
        if let Some(path) = self.additional_config() {
            out.push(path);
        }
        if let Some(run_config) = &self.run_config {
            out.extend(run_config.imported_configs().iter().map(String::as_str));
        }
        out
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

/// Live dependencies and the search directories needed to replay deleted inputs.
#[derive(Debug, Default)]
pub struct TransformInputs {
    pub files: Vec<String>,
    pub roots: Vec<std::path::PathBuf>,
    pub relative: Vec<std::path::PathBuf>,
}
pub type TestTransformMap =
    std::collections::BTreeMap<std::path::PathBuf, std::sync::Arc<TransformInputs>>;

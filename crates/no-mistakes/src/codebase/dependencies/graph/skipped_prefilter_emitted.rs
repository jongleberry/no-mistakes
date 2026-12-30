/// Indexed lookup for emitted JS output paths so the skipped-import prefilter
/// only admits specifiers whose joined path, `paths` target, or `baseUrl` can
/// reach an actual emitted output.
pub(crate) struct EmittedPrefilterIndex {
    exact: crate::fx::PathSet,
    stems: crate::fx::PathSet,
    ancestors: crate::fx::PathSet,
}

impl EmittedPrefilterIndex {
    pub(crate) fn empty() -> Self {
        Self {
            exact: crate::fx::PathSet::default(),
            stems: crate::fx::PathSet::default(),
            ancestors: crate::fx::PathSet::default(),
        }
    }

    pub(crate) fn from_outputs(root: &Path, outputs: &[PathBuf]) -> Self {
        if outputs.is_empty() {
            return Self::empty();
        }
        let mut index = Self::empty();
        for output in outputs {
            let normalized = crate::codebase::ts_resolver::normalize_path(output);
            index.stems.insert(normalized.with_extension(""));
            if normalized.file_stem().is_some_and(|stem| stem == "index") {
                if let Some(parent) = normalized.parent() {
                    index.stems.insert(parent.to_path_buf());
                }
            }
            let mut dir = normalized.parent();
            while let Some(current) = dir {
                if !index.ancestors.insert(current.to_path_buf()) {
                    break;
                }
                if current == root {
                    break;
                }
                dir = current.parent();
            }
            index.exact.insert(normalized);
        }
        index
    }

    pub(crate) fn is_empty(&self) -> bool {
        self.exact.is_empty()
    }

    pub(crate) fn matches_joined_path(&self, joined: &Path) -> bool {
        if self.exact.is_empty() {
            return false;
        }
        self.exact.contains(joined)
            || self.stems.contains(joined)
            || (joined.extension().is_some() && self.stems.contains(&joined.with_extension("")))
    }

    pub(crate) fn matches_relative_or_absolute(&self, specifier: &str, importing_file: &Path) -> bool {
        if self.exact.is_empty() {
            return false;
        }
        let clean = specifier
            .split(['?', '#'])
            .next()
            .unwrap_or(specifier)
            .trim_end_matches('/');
        if clean.is_empty() {
            return false;
        }
        let joined = if Path::new(clean).is_absolute() {
            crate::codebase::ts_resolver::normalize_path(Path::new(clean))
        } else {
            let Some(parent) = importing_file.parent() else {
                return false;
            };
            crate::codebase::ts_resolver::normalize_path(&parent.join(clean))
        };
        self.matches_joined_path(&joined)
    }

    pub(crate) fn dir_contains_output(&self, dir: &Path) -> bool {
        !self.ancestors.is_empty() && self.ancestors.contains(dir)
    }
}

#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
#[path = "skipped_prefilter_emitted_tests.rs"]
mod emitted_tests;

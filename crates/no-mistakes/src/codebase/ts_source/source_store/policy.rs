use super::SourceStore;
use crate::codebase::dependencies::extract::is_indexable;
use crate::config::v2::schema::FilesystemConfig;
use globset::{GlobBuilder, GlobSet, GlobSetBuilder};
use no_mistakes_rule_kernel::paths::without_dot_slash;
use std::fs::File;
use std::io::{self, Read};
use std::path::{Path, PathBuf};

const DEFAULT_LIMIT: u64 = 1_000_000;
pub(super) const LISTED: &str = "skipped by filesystem.skipFiles";
pub(super) const SAMPLE: usize = 8192;
fn size_limited(path: &Path) -> bool {
    let extension = path.extension().and_then(|s| s.to_str());
    is_indexable(path) || matches!(extension, Some("java" | "kt" | "kts"))
}

pub(super) struct ReadPolicy {
    root: PathBuf,
    listed: GlobSet,
    limit: u64,
    minified: bool,
}

impl SourceStore {
    pub(crate) fn projection(self: &std::sync::Arc<Self>) -> Self {
        let mut view = Self::new_observed(self.inventory.clone(), self.observer.clone());
        view.complete_inventory = self.complete_inventory;
        view.physical = Some(self.clone());
        view
    }

    pub(crate) fn inherit_policy(&mut self, request: &Self) {
        self.policy = request.policy.clone();
        self.skipped = request.skipped.clone();
    }

    pub(crate) fn has_read_policy(&self) -> bool {
        self.policy.get().is_some()
    }

    pub(crate) fn configure_reads(
        &self,
        root: &Path,
        config: &FilesystemConfig,
    ) -> anyhow::Result<()> {
        let mut builder = GlobSetBuilder::new();
        for pattern in &config.skip_files {
            builder.add(
                GlobBuilder::new(without_dot_slash(pattern))
                    .literal_separator(true)
                    .build()?,
            );
        }
        let policy = ReadPolicy {
            root: root.to_owned(),
            listed: builder.build()?,
            limit: config.max_file_size.unwrap_or(DEFAULT_LIMIT),
            minified: config.skip_minified,
        };
        self.policy.get_or_init(|| policy);
        Ok(())
    }

    /// Only attempted reads are gaps. Keep inventory-only paths out of diagnostics.
    #[doc(hidden)]
    pub fn skipped_sources(&self) -> std::collections::BTreeMap<PathBuf, String> {
        self.skipped
            .get()
            .into_iter()
            .flat_map(|map| map.iter())
            .map(|entry| (entry.key().clone(), entry.value().clone()))
            .collect()
    }

    #[doc(hidden)]
    pub fn automatic_skip_warnings(&self, root: &Path) -> Vec<String> {
        self.skipped_sources()
            .into_iter()
            .filter_map(|(path, reason)| {
                let relative = path.strip_prefix(root).unwrap_or(&path);
                (reason != LISTED).then(|| format!("{}: {reason}", relative.display()))
            })
            .collect()
    }

    pub(crate) fn listed_reason(detail: &str) -> bool {
        detail == LISTED
    }

    pub(crate) fn is_skip_reason(detail: &str) -> bool {
        detail == LISTED || Self::automatic_skip_reason(detail)
    }

    pub(crate) fn automatic_skip_reason(detail: &str) -> bool {
        detail.starts_with("exceeds filesystem.maxFileSize")
            || detail.starts_with("minified JavaScript skipped,")
    }

    pub fn skipped_source(&self, path: &Path) -> bool {
        self.skipped.get().is_some_and(|map| map.contains_key(path))
    }

    pub(super) fn skip(&self, path: &Path, error: io::Error) -> io::Error {
        self.skipped
            .get_or_init(Default::default)
            .insert(path.to_owned(), error.to_string());
        error
    }

    #[doc(hidden)]
    pub fn listed(&self, path: &Path) -> bool {
        self.policy.get().is_some_and(|p| {
            path.strip_prefix(&p.root)
                .is_ok_and(|relative| p.listed.is_match(relative))
        })
    }

    pub(super) fn constraints(&self, path: &Path) -> io::Result<(u64, bool)> {
        let policy = self.policy.get();
        if self.listed(path) {
            return Err(self.skip(path, io::Error::other(LISTED)));
        }
        if !size_limited(path) {
            return Ok((0, false));
        }
        let minified = policy.is_some_and(|p| p.minified)
            && matches!(
                path.extension().and_then(|s| s.to_str()),
                Some("js" | "jsx" | "mjs" | "cjs")
            );
        if minified
            && path
                .file_name()
                .and_then(|s| s.to_str())
                .is_some_and(|name| {
                    [".min.js", ".min.mjs", ".min.cjs"]
                        .iter()
                        .any(|suffix| name.ends_with(suffix))
                })
        {
            return Err(self.skip(path, minified_error()));
        }
        let limit = policy.map_or(DEFAULT_LIMIT, |p| p.limit);
        Ok((limit, minified))
    }

    pub(super) fn read_bytes(&self, path: &Path) -> io::Result<Vec<u8>> {
        let (limit, minified) = self.constraints(path)?;
        if !size_limited(path) {
            return std::fs::read(path);
        }
        if let Some(bytes) = self.resume_sample(path) {
            return bytes;
        }
        let file = File::open(path)?;
        // Reject regular bundles before allocating their payload. The bounded read
        // also protects against a growing file and streams with no reported size.
        if limit != 0 && file.metadata()?.len() > limit {
            return Err(self.skip(path, size_error(limit)));
        }
        let mut reader = file.take(if limit == 0 {
            u64::MAX
        } else {
            limit.saturating_add(1)
        });
        let mut bytes = Vec::new();
        if minified {
            reader
                .by_ref()
                .take(SAMPLE as u64)
                .read_to_end(&mut bytes)?;
            // Require a full sample so a single short generated line cannot decide.
            if packed(&bytes) {
                return Err(self.skip(path, minified_error()));
            }
        }
        reader.read_to_end(&mut bytes)?;
        if limit != 0 && bytes.len() as u64 > limit {
            return Err(self.skip(path, size_error(limit)));
        }
        Ok(bytes)
    }
}

pub(super) fn packed(bytes: &[u8]) -> bool {
    bytes.len() >= SAMPLE && bytes[..SAMPLE].iter().filter(|&&b| b == b'\n').count() < 8
}

pub(super) fn size_error(limit: u64) -> io::Error {
    io::Error::other(format!(
        "exceeds filesystem.maxFileSize ({limit} bytes), raise it or set it to 0"
    ))
}

pub(super) fn minified_error() -> io::Error {
    io::Error::other(
        "minified JavaScript skipped, set filesystem.skipMinified to false to analyze it",
    )
}

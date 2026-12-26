// Included into `data_pw_query` via `include!`; shares that module's imports.
// Public report and filter types for `data-pw`.

/// Which sections to include in the report.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DataPwInclude {
    pub source: bool,
    pub test: bool,
}

impl Default for DataPwInclude {
    fn default() -> Self {
        Self {
            source: true,
            test: true,
        }
    }
}

impl DataPwInclude {
    /// Parse a comma-separated `--include` spec (subset of `source,test`).
    /// `None` includes both sections.
    pub fn parse(spec: Option<&str>) -> Result<Self> {
        let Some(spec) = spec else {
            return Ok(Self::default());
        };
        let mut include = Self {
            source: false,
            test: false,
        };
        for raw in spec.split(',') {
            match raw.trim() {
                "" => continue,
                "source" => include.source = true,
                "test" => include.test = true,
                other => bail!("unknown --include section: {other} (expected source,test)"),
            }
        }
        if !include.source && !include.test {
            bail!("--include must name at least one of: source,test");
        }
        Ok(include)
    }
}

/// A single `attribute="value"` occurrence.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize)]
pub struct DataPwHit {
    pub file: String,
    pub line: usize,
    pub attribute: String,
}

/// The full `data-pw <value>` report.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct DataPwReport {
    pub value: String,
    pub attributes: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub source: Option<Vec<DataPwHit>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub test: Option<Vec<DataPwHit>>,
    /// Scanned files that could not be read, so their matches are missing.
    /// Left out when every scanned file was read.
    #[serde(rename = "incompleteFiles", skip_serializing_if = "Vec::is_empty")]
    pub incomplete_files: Vec<no_mistakes_ts_facts::unread::IncompleteFile>,
}

impl DataPwReport {
    /// Deduplicated, sorted union of all matched file paths, for `--format paths`.
    pub fn paths(&self) -> Vec<String> {
        let mut paths: BTreeSet<String> = BTreeSet::new();
        for section in [&self.source, &self.test].into_iter().flatten() {
            for hit in section {
                paths.insert(hit.file.clone());
            }
        }
        paths.into_iter().collect()
    }
}

fn build_globset(patterns: &[String]) -> Result<GlobSet> {
    let mut builder = GlobSetBuilder::new();
    for pattern in patterns {
        let glob = GlobBuilder::new(pattern.trim_start_matches("./"))
            .literal_separator(false)
            .build()?;
        builder.add(glob);
    }
    Ok(builder.build()?)
}

/// Apply the scanner's existing match and skip-descent semantics to the shared
/// ignore-aware candidate list.
fn discover_files_from_visible_paths(
    root: &Path,
    files: &[PathBuf],
    extra_skip: &[String],
) -> Vec<PathBuf> {
    files
        .iter()
        .filter(|path| {
            path.strip_prefix(root)
                .is_ok_and(|rel| !rel_path_under_skip_dir(rel, extra_skip))
        })
        .filter(|path| has_source_extension(path))
        // Keep the scanner's non-link-following discovery semantics, while
        // retaining paths whose metadata fails with anything other than
        // NotFound (e.g. PermissionDenied on an unsearchable directory) so the
        // read step records them in incompleteFiles and warns on stderr.
        .filter(|path| match std::fs::symlink_metadata(path) {
            Ok(metadata) => metadata.is_file(),
            Err(error) => error.kind() != std::io::ErrorKind::NotFound,
        })
        .cloned()
        .collect()
}

fn has_source_extension(path: &Path) -> bool {
    let ext = path.extension().and_then(|ext| ext.to_str()).unwrap_or("");
    SOURCE_EXTENSIONS.contains(&ext)
}

/// True if any ancestor directory component of `rel` (a path relative to the
/// discovery root, as returned by `git ls-files`) is a skip directory. This
/// mirrors [`is_skip_dir`]'s per-directory-entry check during a live
/// filesystem walk, where descent stops at the first skip dir: a match at
/// any depth disqualifies the file.
fn rel_path_under_skip_dir(rel: &Path, extra_skip: &[String]) -> bool {
    rel.parent()
        .into_iter()
        .flat_map(Path::components)
        .any(|component| {
            let name = component.as_os_str().to_str().unwrap_or_default();
            is_skip_dir_name(name, extra_skip)
        })
}

/// Skip dot-directories and the usual build artifacts, plus any directory named
/// in the configured `filesystem.skip_directories`.
fn is_skip_dir_name(name: &str, extra_skip: &[String]) -> bool {
    name.starts_with('.')
        || matches!(
            name,
            "node_modules" | "target" | "dist" | "build" | "coverage"
        )
        || extra_skip.iter().any(|skip| skip == name)
}

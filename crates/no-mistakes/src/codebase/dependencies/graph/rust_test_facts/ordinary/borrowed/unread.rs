//! An include whose file cannot be told.
use std::path::{Path, PathBuf};

/// Code that compiles another file, where the file cannot be told.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct UnreadInclude {
    pub(crate) file: PathBuf,
    pub(crate) line: Option<usize>,
    /// The folder of the package that compiles it.
    pub(crate) package: Option<PathBuf>,
    /// The name that the facts use for that package.
    pub(crate) package_name: Option<String>,
    /// `quote!` writes it, so another package can be the one that compiles it.
    pub(crate) elsewhere: bool,
    /// A name link between listed files can be missing because of it.
    pub(crate) hides_links: bool,
    /// What the path of the file ends in, when that much can be read.
    pub(crate) ends_with: Option<String>,
}

impl UnreadInclude {
    pub(crate) fn message(&self) -> String {
        let Some(line) = self.line else {
            let name = self.ends_with.as_deref().unwrap_or_default();
            let name = name.trim_start_matches('/');
            return format!("the file is not valid Rust, and it names `{name}`");
        };
        match &self.ends_with {
            Some(ending) => format!(
                "line {line}: may compile a file of another package whose path ends in `{ending}`"
            ),
            None => format!("line {line}: the path of an included file cannot be read"),
        }
    }

    /// Whether `file` can be the one that is meant.
    pub(crate) fn can_take(&self, file: &Path) -> bool {
        match &self.ends_with {
            Some(ending) => ends_with(file, ending),
            None => file.extension().is_some_and(|extension| extension == "rs"),
        }
    }
}

pub(super) fn ends_with(file: &Path, ending: &str) -> bool {
    no_mistakes_invocation::RepoPath::slash_os_display(file).ends_with(ending)
}

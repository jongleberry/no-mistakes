use super::super::BaseDir;
use no_mistakes_rule_kernel::validate_options::ConfigPath;

pub enum PathMatch {
    Path,
    PathOrGlob,
    /// Matches a tracked folder or file with a glob whose `*` does not cross `/`.
    FolderGlob,
    /// Match this glob; `Extracted::value` is its spelling for messages.
    Glob(String),
    RepositoryFileGlob,
}

impl PathMatch {
    pub(super) fn folder(allow_globs: bool) -> Self {
        if allow_globs {
            Self::FolderGlob
        } else {
            Self::Path
        }
    }
}

impl From<bool> for PathMatch {
    fn from(allow_globs: bool) -> Self {
        if allow_globs {
            Self::PathOrGlob
        } else {
            Self::Path
        }
    }
}

pub struct Extracted {
    /// Where the value is written in the file.
    pub at: ConfigPath,
    /// A name for the value when its path alone does not say what it is.
    pub label: Option<String>,
    pub value: String,
    pub matching: PathMatch,
    pub base_dir: BaseDir,
}

pub(super) fn is_optional_glob(value: &str) -> bool {
    value.starts_with('!')
        || value
            .split('/')
            .any(|part| part == "node_modules" || part == ".git")
}

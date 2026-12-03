use super::super::BaseDir;

pub(crate) enum PathMatch {
    Path,
    PathOrGlob,
    RepositoryFileGlob,
}

impl From<bool> for PathMatch {
    fn from(allow_globs: bool) -> Self {
        if allow_globs { Self::PathOrGlob } else { Self::Path }
    }
}

pub(crate) struct Extracted {
    pub(crate) field: String,
    pub(crate) value: String,
    pub(crate) matching: PathMatch,
    pub(crate) base_dir: BaseDir,
}

pub(super) fn is_optional_glob(value: &str) -> bool {
    value.starts_with('!')
        || value
            .split('/')
            .any(|part| part == "node_modules" || part == ".git")
}

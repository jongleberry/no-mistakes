use super::FileClassification;

impl FileClassification {
    pub(crate) const DANGLING_SYMLINK: Self = Self {
        lexical_file: false,
        lexical_symlink: true,
        target_file: false,
    };
}

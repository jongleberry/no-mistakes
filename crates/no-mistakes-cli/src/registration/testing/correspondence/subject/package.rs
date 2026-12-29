use super::{Application, Language, Path};

impl Application<'_> {
    pub(super) fn same_subject_package(&self, file: &Path, target: &Path) -> bool {
        self.package(file)
            .zip(self.package(target))
            .is_some_and(|(left, right)| {
                self.subject_package(left, file) == self.subject_package(right, target)
                    || (self.layout.options.language == Language::Csharp
                        && self
                            .dotnet_subjects
                            .get(left)
                            .is_some_and(|source| source == right))
            })
    }

    pub(super) fn subject_package<'a>(&self, root: &'a Path, file: &'a Path) -> &'a Path {
        if self.layout.options.language == Language::Go {
            file.parent().unwrap_or(root)
        } else {
            root
        }
    }
}

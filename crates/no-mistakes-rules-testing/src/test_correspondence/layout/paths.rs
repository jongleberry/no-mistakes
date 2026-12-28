use super::{Language, Layout};
use std::path::{Path, PathBuf};

impl Layout<'_> {
    pub(super) fn rust_test_owner_dir<'a>(
        &self,
        file: &Path,
        directory: &'a Path,
        name: &str,
        test_only_module: bool,
    ) -> Option<&'a Path> {
        if self.options.language != Language::Rust {
            return None;
        }
        if file
            .file_stem()
            .is_some_and(|name| self.directories.iter().any(|dir| name == *dir))
        {
            return Some(directory);
        }
        // A conventional tests/mod.rs may also be a normal production module.
        if name != "mod.rs" || (!test_only_module && self.options.test_directories.is_none()) {
            return None;
        }
        self.directories.iter().find_map(|marker| {
            let marker = Path::new(marker);
            if directory.ends_with(marker) {
                directory.ancestors().nth(marker.components().count())
            } else {
                None
            }
        })
    }

    pub(super) fn add_sources(&self, directory: &Path, stem: &str, expected: &mut Vec<PathBuf>) {
        for ext in self.extensions {
            expected.push(directory.join(format!("{stem}.{ext}")));
            if self.options.language == Language::TypeScript {
                expected.push(directory.join(stem).join(format!("index.{ext}")));
            }
        }
        if self.options.language == Language::Rust {
            expected.push(directory.join(stem).join("mod.rs"));
        }
    }

    pub fn is_test_support(
        &self,
        file: &Path,
        package: &Path,
        project_source: Option<&Path>,
    ) -> bool {
        let Some(name) = file.file_name().and_then(|name| name.to_str()) else {
            return false;
        };
        let Some(directory) = file.parent() else {
            return false;
        };
        let matching_test_directory = || {
            self.directories
                .iter()
                .any(|marker| remove_directory(package, directory, Path::new(marker)).is_some())
        };
        if self.options.language == Language::Python
            && name == "__init__.py"
            && matching_test_directory()
        {
            return true;
        }
        self.options.language != Language::Rust
            && self.integration_relative(file, package).is_none()
            && self.test_stems(name).next().is_none()
            && (project_source.is_some_and(|_| directory.starts_with(package))
                || matching_test_directory())
    }

    pub(super) fn mirrored_source_dirs(
        &self,
        package: &Path,
        directory: &Path,
        known_test: bool,
    ) -> Vec<PathBuf> {
        let mut dirs: Vec<_> = self
            .directories
            .iter()
            .filter_map(|dir| {
                if self.options.language == Language::Rust
                    && self.options.test_directories.is_none()
                    && !known_test
                {
                    let relative = directory
                        .strip_prefix(package)
                        .ok()?
                        .strip_prefix(dir)
                        .ok()?;
                    Some(package.join(relative))
                } else {
                    remove_directory(package, directory, Path::new(dir))
                }
            })
            .collect();
        let relatives: Vec<_> = dirs
            .iter()
            .filter_map(|dir| dir.strip_prefix(package).ok())
            .map(Path::to_path_buf)
            .collect();
        for relative in &relatives {
            for source in &self.source_directories {
                let source_root = package.join(source);
                dirs.push(source_root.join(relative));
                if matches!(self.options.language, Language::Swift | Language::Csharp) {
                    if let Some(adjusted) = source_target(relative) {
                        dirs.push(source_root.join(adjusted));
                    }
                }
            }
        }
        dirs
    }

    pub fn auxiliary_integration(&self, file: &Path, package: &Path, explicit_test: bool) -> bool {
        self.options.language == Language::Rust
            && !explicit_test
            && self
                .integration_relative(file, package)
                .is_some_and(|relative| {
                    let depth = relative.components().count();
                    depth > 1 && !(depth == 2 && relative.ends_with("main.rs"))
                })
    }

    pub(super) fn integration_relative<'p>(
        &self,
        file: &'p Path,
        package: &Path,
    ) -> Option<&'p Path> {
        self.integration_directories
            .iter()
            .find_map(|dir| file.strip_prefix(package.join(dir)).ok())
    }
}

pub(super) fn configured<'a>(value: &'a Option<Vec<String>>, defaults: &[&'a str]) -> Vec<&'a str> {
    value.as_ref().map_or_else(
        || defaults.to_vec(),
        |values| values.iter().map(String::as_str).collect(),
    )
}

pub(super) fn remove_directory(package: &Path, directory: &Path, marker: &Path) -> Option<PathBuf> {
    let relative = directory.strip_prefix(package).ok()?;
    for ancestor in relative.ancestors() {
        if ancestor.ends_with(marker) {
            let mut base = ancestor.to_path_buf();
            for _ in marker.components() {
                base.pop();
            }
            return Some(
                package
                    .join(base)
                    .join(relative.strip_prefix(ancestor).unwrap_or(relative)),
            );
        }
    }
    None
}

pub(super) fn source_target(relative: &Path) -> Option<PathBuf> {
    relative
        .iter()
        .next()
        .and_then(|target| target.to_str())
        .and_then(|target| {
            no_mistakes_testing_engine::test_correspondence::language_meta::test_target_stem(target)
                .map(|stem| {
                    let mut candidate = PathBuf::from(stem);
                    candidate.push(relative.strip_prefix(target).unwrap_or(relative));
                    candidate
                })
        })
}

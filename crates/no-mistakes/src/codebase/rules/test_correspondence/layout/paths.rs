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
}

pub(super) fn configured<'a>(value: &'a Option<Vec<String>>, defaults: &[&'a str]) -> Vec<&'a str> {
    value.as_ref().map_or_else(|| defaults.to_vec(), |values| {
        values.iter().map(String::as_str).collect()
    })
}

pub(super) fn remove_directory(package: &Path, directory: &Path, marker: &Path) -> Option<PathBuf> {
    let relative = directory.strip_prefix(package).ok()?;
    for ancestor in relative.ancestors() {
        if ancestor.ends_with(marker) {
            let mut base = ancestor.to_path_buf();
            for _ in marker.components() {
                base.pop();
            }
            return Some(package.join(base).join(relative.strip_prefix(ancestor).unwrap_or(relative)));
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
            super::super::profiles::test_target_stem(target).map(|stem| {
                let mut candidate = PathBuf::from(stem);
                candidate.push(relative.strip_prefix(target).unwrap_or(relative));
                candidate
            })
        })
}

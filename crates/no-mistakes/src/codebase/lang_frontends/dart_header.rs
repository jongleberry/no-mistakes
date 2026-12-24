//! What one Dart file says about the files that it uses.
use super::directives::DartLink;
use std::path::{Path, PathBuf};

/// A directive's URI and the paths that it can mean.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct DartReach {
    pub(super) link: DartLink,
    pub(super) line: u32,
    pub(super) uri: String,
    pub(super) paths: Vec<PathBuf>,
}

/// The header of one file, until `DartLibraries` holds it.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct DartHeader {
    pub(super) reaches: Vec<DartReach>,
    pub(super) part_of_name: Option<(u32, String)>,
    pub(super) gaps: Vec<DartGap>,
}

/// A directive that gives no link, although the file can depend on it.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct DartGap {
    pub(crate) file: PathBuf,
    pub(crate) line: u32,
    pub(crate) detail: String,
    /// The paths that the directive names, where no file was read.
    pub(super) missing: Vec<PathBuf>,
    /// The one of them that is there, and that only Git hides.
    pub(crate) ignored: Option<PathBuf>,
    pub(super) scope: GapScope,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum GapScope {
    /// Only this library can use the names.
    Library,
    /// Every library that imports this one can use the names too.
    Importers,
    /// As `Importers`, but a part cannot import anything itself.
    Part,
}

impl DartGap {
    pub(super) fn new(file: &Path, line: u32, directive: Option<DartLink>, detail: String) -> Self {
        Self {
            file: file.to_path_buf(),
            line,
            detail,
            missing: Vec::new(),
            ignored: None,
            scope: match directive {
                Some(DartLink::Import) => GapScope::Library,
                Some(DartLink::Part) => GapScope::Part,
                Some(DartLink::Export | DartLink::PartOf) | None => GapScope::Importers,
            },
        }
    }

    /// The changed file that this gap can lead to. An import can lead to each
    /// Dart file, and a `pubspec.yaml` decides where a package is. A part that is
    /// missing leads only to itself: it cannot import anything.
    pub(crate) fn leads_to<'a>(&self, changed: &[&'a Path]) -> Option<&'a Path> {
        let imported = |path: &Path| {
            path.extension().is_some_and(|ext| ext == "dart")
                || path.file_name().is_some_and(|name| name == "pubspec.yaml")
        };
        let mut changed = changed.iter().copied();
        changed.find(|path| match self.hides_dependency() {
            true => imported(path),
            false => self.missing.iter().any(|missing| missing == path),
        })
    }

    pub(crate) fn message(&self) -> String {
        format!("line {}: {}", self.line, self.detail)
    }

    /// What a rule tells people to do about it.
    pub(crate) fn ways_out(&self) -> &'static str {
        match self.ignored {
            Some(_) => {
                "Include the file (commit it, or stop ignoring it in `.gitignore`), or set \
                 `options.unanalyzable` to `advise` or `ignore`."
            }
            None => {
                "Make the directive lead to a file that is read, or set `options.unanalyzable`."
            }
        }
    }

    /// Whether the file can depend on a file that no link leads to. The files
    /// that a missing part can use are those that its library imports.
    pub(crate) fn hides_dependency(&self) -> bool {
        self.scope != GapScope::Part
    }
}

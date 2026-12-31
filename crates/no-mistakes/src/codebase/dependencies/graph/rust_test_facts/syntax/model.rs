use super::unexpanded::Directory;
use super::{Binding, Decl, GlobUse};
use std::path::PathBuf;

pub(in super::super) struct Block {
    pub(in super::super) start: (usize, usize),
    pub(in super::super) parent: Option<usize>,
    pub(in super::super) bindings: Vec<Binding>,
    pub(in super::super) type_names: Vec<(Vec<String>, String)>,
    pub(in super::super) decls: Vec<Decl>,
    pub(in super::super) globs: Vec<GlobUse>,
}

#[derive(Clone)]
pub(in super::super) struct ScopedPath {
    pub(in super::super) block: Option<usize>,
    pub(in super::super) scope: Vec<String>,
    pub(in super::super) segments: Vec<String>,
    pub(in super::super) absolute: bool,
    pub(in super::super) import: Option<bool>,
    pub(in super::super) use_line: Option<u32>,
    /// The path of a macro call. Its last name can only be a macro.
    pub(in super::super) macro_call: bool,
}

/// The module that a call or a declaration stands in.
#[derive(Clone, Default)]
pub(in super::super) struct Spot {
    /// The inline modules that the syntax tree holds.
    pub(in super::super) scope: Vec<String>,
    /// The inline modules below them that only tokens hold.
    pub(in super::super) below: Vec<String>,
    /// In a function, where no path from outside leads to it.
    pub(in super::super) in_block: bool,
}

#[derive(Clone)]
pub(in super::super) struct Module {
    pub(in super::super) scope: Vec<String>,
    pub(in super::super) name: String,
    pub(in super::super) directory: PathBuf,
    pub(in super::super) source_relative: bool,
    pub(in super::super) path: Option<PathBuf>,
    pub(in super::super) features: Vec<String>,
    /// Paths a `cfg_attr` may give instead, and whether only tests take each.
    pub(in super::super) conditional_paths: Vec<(PathBuf, bool)>,
    pub(in super::super) test_only: bool,
}

impl Module {
    /// A module file that is not one of [`super::Parsed::modules`].
    pub(super) fn in_directory(
        name: &str,
        (directory, source_relative): &Directory,
        path: Option<PathBuf>,
        conditional_paths: Vec<(PathBuf, bool)>,
    ) -> Self {
        // Only whether an inline module is around it counts here.
        let nested = usize::from(*directory != PathBuf::new());
        Self {
            scope: vec![String::new(); nested],
            name: name.to_string(),
            directory: directory.clone(),
            source_relative: *source_relative,
            path,
            features: Vec::new(),
            conditional_paths,
            test_only: false,
        }
    }
}

pub(in super::super) struct Inline {
    pub(in super::super) parent: Vec<String>,
    pub(in super::super) name: String,
    pub(in super::super) line: usize,
    pub(in super::super) paths: Vec<ScopedPath>,
}

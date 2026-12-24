//! What a module name stands for. One name has several files when `cfg` picks
//! between them.
use super::{Module, Modules};
use std::path::Path;

/// The files one module name may stand for.
#[derive(Default)]
pub(super) struct ChildFiles<'a> {
    /// Files a declaration reads when no `cfg_attr` changes its path.
    plain: Vec<&'a Path>,
    /// Files that a `cfg_attr` path names.
    conditional: Vec<&'a Path>,
}

impl<'a> ChildFiles<'a> {
    pub(super) fn add(&mut self, file: &'a Path, conditional: bool) {
        let files = if conditional {
            &mut self.conditional
        } else {
            &mut self.plain
        };
        if !files.contains(&file) {
            files.push(file);
        }
    }

    /// The one file a path through the name leads to: the default file, or the
    /// only one there is. Two declarations of one name leave it open.
    fn resolved(&self) -> Option<&'a Path> {
        match (self.plain.as_slice(), self.conditional.as_slice()) {
            ([file], _) | ([], [file]) => Some(file),
            _ => None,
        }
    }
}

impl<'a> Modules<'a> {
    fn child_files(&self, module: &Module<'a>, name: &str) -> Option<&ChildFiles<'a>> {
        let declared = |module: &Module<'a>| self.children.get(module)?.get(name);
        declared(module).or_else(|| {
            let included = self.includes_by_module.get(module)?;
            included
                .iter()
                .find_map(|file| declared(&Module::root(file)))
        })
    }

    pub(in super::super) fn child(
        &self,
        module: &Module<'a>,
        name: &str,
    ) -> Option<Option<Module<'a>>> {
        if let Some(files) = self.child_files(module, name) {
            return Some(files.resolved().map(Module::root));
        }
        self.inline_child(module, name).map(Some)
    }

    fn inline_child(&self, module: &Module<'a>, name: &str) -> Option<Module<'a>> {
        let (_, parsed) = self.inventory.get(module.file)?;
        parsed
            .inline_modules
            .iter()
            .any(|(scope, candidate)| *scope == module.inline && candidate == name)
            .then(|| {
                let mut child = module.clone();
                child.inline.push(name.to_owned());
                child
            })
    }

    /// What another build takes for the module `name`, besides the file that
    /// [`Self::child`] gives: another file, or a module written inline.
    pub(in super::super) fn rival_children(
        &self,
        module: &Module<'a>,
        name: &str,
    ) -> impl Iterator<Item = Module<'a>> + '_ {
        let files = self.child_files(module, name);
        let inline = files.and_then(|_| self.inline_child(module, name));
        let files = files.into_iter().flat_map(|files| {
            let resolved = files.resolved();
            let all = files.plain.iter().chain(&files.conditional).copied();
            all.filter(move |file| Some(*file) != resolved)
                .map(Module::root)
        });
        files.chain(inline)
    }

    /// Files that only a test build takes for a module that has another source
    /// in the product.
    pub(in super::super) fn stand_ins(&self) -> impl Iterator<Item = &'a Path> + '_ {
        self.children_by_file.iter().flat_map(|(parent, links)| {
            let parsed = self.inventory.get(parent).map(|(_, parsed)| *parsed);
            let tests = links.iter().filter(|link| link.3);
            tests
                .filter(move |(scope, name, _, _)| {
                    let same = |s: &[String], n: &str| s == scope.as_slice() && n == *name;
                    links.iter().any(|(s, n, _, test)| !test && same(s, n))
                        || parsed.is_some_and(|p| p.inline_modules.iter().any(|(s, n)| same(s, n)))
                })
                .map(|link| link.2)
        })
    }
}

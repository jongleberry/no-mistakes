//! In which packages a macro can be called.
use super::super::super::super::syntax::unexpanded::Defined;
use super::super::By;
use super::Expansions;
use std::path::Path;

impl Expansions<'_> {
    pub(super) fn can_call(&self, name: &str, home: &Path, file: &Path, by: &By) -> bool {
        let mut defined = self.defined.get(name).into_iter().flatten();
        defined.any(|(at, one)| *at == home && self.reaches(one, home, file, by))
    }

    /// Whether code in `file` can call `defined`. Without `#[macro_export]`, a
    /// macro is only known in the packages that compile its file.
    pub(super) fn reaches(&self, defined: &Defined, home: &Path, file: &Path, by: &By) -> bool {
        if defined.nested || home == file {
            return true;
        }
        let homes = self.compilers(home, by);
        self.compilers(file, by).any(|caller| {
            homes
                .clone()
                .any(|home| caller == home || (defined.exported && self.can_depend(caller, home)))
        })
    }

    fn compilers<'b>(
        &'b self,
        file: &'b Path,
        by: &'b By,
    ) -> impl Iterator<Item = Option<&'b Path>> + Clone {
        let borrowers = by.get(file).into_iter().flatten().map(Option::as_deref);
        std::iter::once(self.workspace.package_dir(file)).chain(borrowers)
    }

    fn can_depend(&self, package: Option<&Path>, on: Option<&Path>) -> bool {
        let package = package.and_then(|dir| self.workspace.packages.get(dir));
        let reachable = package.and_then(|package| package.reachable.as_ref());
        reachable.is_none_or(|dirs| on.is_none_or(|on| dirs.contains(on)))
    }
}

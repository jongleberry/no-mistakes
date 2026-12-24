//! Where the body of a macro ends up, and in which packages it can be called.
use super::super::super::super::syntax::unexpanded::{Call, Defined};
use super::super::super::super::syntax::Spot;
use super::super::By;
use super::Expansions;
use std::path::Path;

/// A file where something is expanded, with what the call passes.
#[derive(Clone)]
pub(super) struct Site<'a> {
    pub(super) file: &'a Path,
    pub(super) spot: Spot,
    pub(super) arguments: Vec<&'a str>,
    /// Whether each argument is the whole of what a macro parameter holds.
    pub(super) plain: bool,
}

impl<'a> Expansions<'a> {
    /// The calls of the macro `name` that `home` defines. A call in the body of
    /// another macro is expanded where that one is called.
    pub(super) fn sites(
        &self,
        name: &'a str,
        home: &'a Path,
        by: &By,
        around: &mut Vec<&'a str>,
    ) -> Vec<Site<'a>> {
        if around.contains(&name) {
            return Vec::new();
        }
        around.push(name);
        let mut sites = Vec::new();
        for &(file, call) in self.calls.get(name).into_iter().flatten() {
            if !self.can_call(name, home, file, by) {
                continue;
            }
            let inner = Site::new(file, call);
            let Some(outer) = &call.within else {
                sites.push(inner);
                continue;
            };
            for mut site in self.sites(outer, file, by, around) {
                site.spot.below.extend(call.spot.below.iter().cloned());
                if call.forwards {
                    // `$name` alone hands on the argument as it is.
                    site.plain &= inner.arguments.len() == 1;
                    site.arguments.extend(&inner.arguments);
                } else {
                    (site.arguments, site.plain) = (inner.arguments.clone(), inner.plain);
                }
                sites.push(site);
            }
        }
        around.pop();
        sites
    }

    /// Whether `by` can add a call of a macro that takes a file.
    pub(in super::super) fn calls_change_with(&self, by: &By) -> bool {
        self.written.iter().any(|(file, written)| {
            let calls = written
                .within
                .as_deref()
                .and_then(|name| self.calls.get(name));
            let mut calls = calls.into_iter().flatten();
            calls.any(|(at, call)| {
                call.within.is_some() || by.contains_key(*file) || by.contains_key(*at)
            })
        })
    }

    fn can_call(&self, name: &str, home: &Path, file: &Path, by: &By) -> bool {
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

impl<'a> Site<'a> {
    pub(super) fn plain(file: &'a Path) -> Self {
        Self {
            file,
            spot: Spot::default(),
            arguments: Vec::new(),
            plain: false,
        }
    }

    fn new(file: &'a Path, call: &'a Call) -> Self {
        Self {
            file,
            spot: call.spot.clone(),
            arguments: call.arguments.iter().map(String::as_str).collect(),
            plain: call.plain,
        }
    }
}

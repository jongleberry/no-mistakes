//! Where the body of a macro ends up, and in which packages it can be called.
use super::super::super::super::syntax::unexpanded::{
    Bindings, Defined, Taken, Unexpanded, Within,
};
use super::super::super::super::syntax::Spot;
use super::super::By;
use super::Expansions;
use proc_macro2::TokenTree;
use std::path::Path;

/// A file where something is expanded, with what the call gives the parameters.
/// `None` when that cannot be told.
#[derive(Clone)]
pub(super) struct Site<'a> {
    pub(super) file: &'a Path,
    pub(super) spot: Spot,
    pub(super) bindings: Option<Bindings>,
}

/// The calls to look for.
struct Search<'a, 'b> {
    by: &'b By,
    /// Only calls that name a file themselves, or hand on an argument that does.
    with_files: bool,
    around: Vec<(&'a Path, &'a Within)>,
    /// A macro calls itself, so there can be more calls than were found.
    cyclic: bool,
    /// Rules that call each other lead to very many ways through them.
    steps_left: usize,
}

const MAX_STEPS: usize = 64;

impl<'a> Expansions<'a> {
    /// Where the rule `within` of a macro that `home` defines is expanded. A call
    /// in the body of another macro is expanded where that one is called.
    pub(super) fn sites(
        &self,
        within: &'a Within,
        home: &'a Path,
        by: &By,
        with_files: bool,
    ) -> Vec<Site<'a>> {
        let mut search = Search {
            by,
            with_files,
            around: Vec::new(),
            cyclic: false,
            steps_left: MAX_STEPS,
        };
        let mut sites = self.expanded(within, home, &mut search);
        if search.cyclic {
            let more: Vec<_> = sites.iter().map(Site::unsure).collect();
            sites.extend(more);
        }
        sites
    }

    fn expanded(
        &self,
        within: &'a Within,
        home: &'a Path,
        search: &mut Search<'a, '_>,
    ) -> Vec<Site<'a>> {
        search.around.push((home, within));
        let mut sites = Vec::new();
        let calls = self.calls.get(within.name.as_str()).into_iter().flatten();
        let (direct, nested): (Vec<_>, Vec<_>) = calls.partition(|(_, call)| call.within.is_none());
        for &(file, call) in direct.into_iter().chain(nested) {
            if !self.can_call(&within.name, home, file, search.by) {
                continue;
            }
            // Before its arguments are filled in, the call can already exclude the rule.
            let written = call.tokens();
            let taken = self.takes(within, home, written.as_deref());
            if matches!(taken, Taken::No) {
                continue;
            }
            let Some(outer) = &call.within else {
                if !search.with_files || !call.files.is_empty() {
                    sites.push(Site::new(file, call.spot.clone(), taken));
                }
                continue;
            };
            if search.around.contains(&(file, outer)) || search.steps_left == 0 {
                search.cyclic = true;
                continue;
            }
            search.steps_left -= 1;
            let with_files = search.with_files;
            search.with_files &= call.files.is_empty();
            let around = self.expanded(outer, file, search);
            search.with_files = with_files;
            for site in around {
                let mut spot = site.spot;
                spot.below.extend(call.spot.below.iter().cloned());
                let rounds = match &site.bindings {
                    _ if !call.forwards => written.clone().map(|written| vec![written]),
                    Some(bindings) => call.arguments(bindings),
                    None => None,
                };
                let Some(rounds) = rounds else {
                    sites.push(Site::new(site.file, spot, Taken::Unsure));
                    continue;
                };
                for round in rounds {
                    match self.takes(within, home, Some(&round)) {
                        Taken::No => {}
                        taken => sites.push(Site::new(site.file, spot.clone(), taken)),
                    }
                }
            }
        }
        search.around.pop();
        sites
    }

    fn takes(&self, within: &Within, home: &Path, call: Option<&[TokenTree]>) -> Taken {
        let (Some(tokens), Some(call)) = (self.tokens.get(home), call) else {
            return Taken::Unsure;
        };
        let mut read = self.matchers.borrow_mut();
        let key = (home.to_path_buf(), within.macro_at);
        let matchers = read
            .entry(key)
            .or_insert_with(|| tokens.matchers(within.macro_at));
        Unexpanded::taken(matchers, within, call)
    }

    /// Whether `by` can add a call of a macro that takes a file.
    pub(in super::super) fn calls_change_with(&self, by: &By) -> bool {
        self.written.iter().any(|(file, written)| {
            let calls = written
                .within
                .as_ref()
                .and_then(|within| self.calls.get(within.name.as_str()));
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
    pub(super) fn new(file: &'a Path, spot: Spot, taken: Taken) -> Self {
        let bindings = match taken {
            Taken::Bound(bindings) => Some(bindings),
            Taken::No | Taken::Unsure => None,
        };
        Self {
            file,
            spot,
            bindings,
        }
    }

    fn unsure(&self) -> Self {
        Self::new(self.file, self.spot.clone(), Taken::Unsure)
    }
}

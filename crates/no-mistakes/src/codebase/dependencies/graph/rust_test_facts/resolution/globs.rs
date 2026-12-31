//! What glob imports bring in under the name of a module that a build can lack.
//! `index_globs` resolves every glob in rounds until nothing changes (at most
//! `ROUNDS` rounds), clearing cached name searches each time. Once indexed,
//! every `(module, name)` pair is searched once: the search finds each module
//! that can supply the name, so following one of them does not search again
//! from there.
use super::beside::{Expansion, Kind};
use super::{Module, Resolver};
use crate::fx::{fx_map, FxHashMap, FxHashSet};
use std::path::Path;
use std::sync::{Arc, OnceLock};

/// A glob in a chain can need what another one brings in.
const ROUNDS: usize = 16;

/// The modules one glob import takes names from, and the files with an import
/// on the way to them.
#[derive(PartialEq)]
struct Source<'a> {
    modules: Vec<Module<'a>>,
    through: Vec<&'a Path>,
}

/// The modules that hold a name, and the files with an import on the way.
#[derive(Default)]
pub(super) struct Supplied<'a> {
    holders: Vec<Module<'a>>,
    through: Vec<&'a Path>,
}

type Sources<'a> = FxHashMap<Module<'a>, Vec<Source<'a>>>;
type SuppliedNames<'a> = FxHashMap<&'a str, OnceLock<Supplied<'a>>>;

#[derive(Default)]
pub(in super::super) struct Globs<'a> {
    sources: Sources<'a>,
    supplied: FxHashMap<Module<'a>, SuppliedNames<'a>>,
}

impl<'a> Resolver<'a, '_> {
    /// Resolves the globs of the run, before any path asks for them. Each round
    /// reads what the one before found, until nothing changes.
    pub(in super::super) fn index_globs(&mut self) {
        if self.modules.glob_names.is_empty() {
            return;
        }
        self.globs = self.glob_round(fx_map());
        for _ in 0..ROUNDS {
            let sources = self.glob_sources();
            let stable = self.globs.sources == sources;
            self.globs = self.glob_round(sources);
            if stable {
                break;
            }
        }
    }

    // Only conditional names can need a search. Give each its own cell, fresh
    // for each round and shared by all jobs linking against the final sources.
    fn glob_round(&self, sources: Sources<'a>) -> Arc<Globs<'a>> {
        let mut supplied = fx_map();
        for (module, names) in &self.modules.glob_names {
            let cells = names.iter().map(|&name| (name, OnceLock::new())).collect();
            supplied.insert(module.clone(), cells);
        }
        Arc::new(Globs { sources, supplied })
    }

    fn glob_sources(&self) -> Sources<'a> {
        let mut found: Sources<'a> = fx_map();
        for (module, (file, path)) in &self.modules.globs {
            self.clear();
            let source = self.resolve_path(module.clone(), &path.segments, path, 16);
            let mut modules = self.targets.take();
            modules.extend(source);
            let mut seen = FxHashSet::default();
            modules.retain(|source| source != module && seen.insert(source.clone()));
            let mut through = self.through.take();
            through.push(file);
            through.sort_unstable();
            through.dedup();
            let source = Source { modules, through };
            found.entry(module.clone()).or_default().push(source);
        }
        found
    }

    fn supplies(&self, module: &Module<'a>, name: &str) -> bool {
        let names = self.modules.glob_names.get(module);
        names.is_some_and(|names| names.contains(name))
    }

    /// What the globs of `module` bring in as `name`, when that is a module
    /// that a build can lack.
    pub(super) fn supplied(&self, module: &Module<'a>, name: &str) -> Option<&Supplied<'a>> {
        let cell = self.globs.supplied.get(module)?.get(name)?;
        // The search only reads the frozen sources. Following the holders,
        // which may ask about this same name again, happens after it returns.
        Some(cell.get_or_init(|| self.search_globs(module, name)))
    }

    fn search_globs(&self, module: &Module<'a>, name: &str) -> Supplied<'a> {
        let sources = &self.globs.sources;
        let mut places: FxHashMap<Module<'a>, usize> = fx_map();
        places.insert(module.clone(), 0);
        let mut reached = vec![module.clone()];
        // For each module reached, the globs that lead to it.
        let mut importers: Vec<Vec<(usize, &Source<'a>)>> = vec![Vec::new()];
        let mut found = Supplied::default();
        let mut pending = Vec::new();
        let mut next = 0;
        while let Some(current) = reached.get(next).cloned() {
            let holds = next > 0 && self.holds(&current, name);
            // A build can lack what this module holds, and take the name from
            // a glob in it.
            let open = !holds || self.supplies(&current, name);
            if holds || (next > 0 && self.includes(&current, name)) {
                pending.push(next);
                found.holders.push(current.clone());
            }
            if open {
                for source in sources.get(&current).into_iter().flatten() {
                    for target in &source.modules {
                        let place = *places.entry(target.clone()).or_insert(reached.len());
                        if place == reached.len() {
                            reached.push(target.clone());
                            importers.push(Vec::new());
                        }
                        importers[place].push((next, source));
                    }
                }
            }
            next += 1;
        }
        let mut used = FxHashSet::default();
        while let Some(place) = pending.pop() {
            if !used.insert(place) {
                continue;
            }
            for (importer, source) in &importers[place] {
                found.through.extend_from_slice(&source.through);
                found.through.push(reached[*importer].file);
                pending.push(*importer);
            }
        }
        found.through.sort_unstable();
        found.through.dedup();
        found
    }

    /// Follows `segments` into each module that `supplied` found for the first.
    pub(super) fn pass_supplied(
        &self,
        supplied: &Supplied<'a>,
        module: &Module<'a>,
        (name, segments): (&str, &[String]),
        aliases_left: usize,
    ) {
        let Some(left) = aliases_left.checked_sub(1) else {
            return;
        };
        let key = Expansion::new(Kind::Glob, module, name, &segments[1..], aliases_left);
        self.expand(key, || {
            let known = self.targets.borrow().len();
            for holder in &supplied.holders {
                self.searched.borrow_mut().clear();
                if self.holds(holder, name) {
                    let target = self.resolve_from(holder.clone(), segments, left, true);
                    self.targets.borrow_mut().extend(target);
                } else {
                    self.pass_beside(holder, segments, left, false);
                }
            }
            if self.targets.borrow().len() > known {
                let mut through = self.through.borrow_mut();
                through.extend_from_slice(&supplied.through);
            }
        });
    }
}

//! Every name a module exports, read while its program is parsed, so a file
//! that imports one never has this module parsed again.
use super::{ExportedLiterals, ImportKind, Module, Program};
use std::collections::{BTreeMap, BTreeSet};

/// The literal lists and string types one module exports.
#[derive(Debug, Clone, Default)]
pub struct ModuleLiterals(BTreeMap<(String, ImportKind), ExportedLiterals>);

impl ModuleLiterals {
    pub fn collect(program: &Program<'_>, source: &str) -> Self {
        let module = Module::read(program);
        let names: BTreeSet<&String> = module
            .exports
            .keys()
            .chain(module.forwards.keys())
            .collect();
        let mut found = BTreeMap::new();
        for name in names {
            for kind in [ImportKind::Type, ImportKind::Query, ImportKind::Filter] {
                if let Some(literals) = super::literals(&module, program, source, name, kind) {
                    found.insert((name.clone(), kind), literals);
                }
            }
        }
        Self(found)
    }

    pub fn get(&self, name: &str, kind: ImportKind) -> Option<&ExportedLiterals> {
        self.0.get(&(name.to_owned(), kind))
    }

    pub fn has_filterable(&self) -> bool {
        self.0
            .iter()
            .any(|((_, kind), literals)| is_own_list(*kind, literals))
    }

    /// Keep a list this module declares for filtering only when `keep` says
    /// the module leaves it unwritten.
    pub fn retain_filterable(&mut self, keep: impl Fn(&str) -> bool) {
        self.0
            .retain(|(name, kind), literals| !is_own_list(*kind, literals) || keep(name));
    }
}

fn is_own_list(kind: ImportKind, literals: &ExportedLiterals) -> bool {
    kind == ImportKind::Filter && matches!(literals, ExportedLiterals::Values(_))
}

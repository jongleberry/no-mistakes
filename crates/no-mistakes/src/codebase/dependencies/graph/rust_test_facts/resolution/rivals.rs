//! Names that `cfg` leaves open. Every file one of them can lead to is used.
use super::{Module, Resolver};

/// A name can have rivals of both kinds. Following one must not skip the other.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub(in super::super) enum Kind {
    Import,
    Module,
}

/// A rival name as a path met it: its kind, the module, the name, the rest of
/// the path and the alias steps left.
pub(in super::super) type Expansion<'a> = (Kind, Module<'a>, String, Vec<String>, usize);

impl<'a> Resolver<'a, '_> {
    /// Conditional imports of one name leave its target open. Each one can be
    /// the target, so each file they lead to is used.
    pub(super) fn pass_rivals(
        &self,
        module: &Module<'a>,
        name: &str,
        suffix: &[String],
        aliases_left: usize,
    ) {
        if !self.plan_mode || !self.expands(Kind::Import, module, name, suffix, aliases_left) {
            return;
        }
        for binding in self.modules.bindings_named(module, name) {
            let target = self.resolve_binding(module.clone(), binding, suffix, aliases_left);
            self.targets.borrow_mut().extend(target);
        }
    }

    /// Another build can have an import for the module that `segments` starts
    /// with. The module still decides the path, and what the imports lead to is
    /// used too. One that leads nowhere, such as a function, changes nothing.
    pub(super) fn pass_rival_imports(
        &self,
        module: &Module<'a>,
        segments: &[String],
        aliases_left: usize,
    ) {
        let Some((name, suffix)) = segments.split_first().filter(|_| self.plan_mode) else {
            return;
        };
        if self.modules.binding(module, name).is_none() {
            return;
        }
        let known = self.targets.borrow().len();
        self.pass_rivals(module, name, suffix, aliases_left);
        if self.targets.borrow().len() > known {
            self.pass_through(module.file);
        }
    }

    /// Another build can take another file for the module that `segments` starts
    /// with, so the file the path ends in there is used too.
    pub(super) fn pass_rival_children(
        &self,
        module: &Module<'a>,
        segments: &[String],
        aliases_left: usize,
    ) {
        let Some((name, suffix)) = segments.split_first().filter(|_| self.plan_mode) else {
            return;
        };
        let rivals = self.modules.rival_children(module, name);
        if rivals.is_empty() || !self.expands(Kind::Module, module, name, suffix, aliases_left) {
            return;
        }
        for rival in rivals {
            let target = self.resolve_in(rival, suffix, aliases_left);
            self.targets.borrow_mut().extend(target);
        }
    }

    /// Rivals that expand alike are followed once for each path. The rest of
    /// the path is part of the key: the same name can be met again further in.
    fn expands(
        &self,
        kind: Kind,
        module: &Module<'a>,
        name: &str,
        suffix: &[String],
        aliases_left: usize,
    ) -> bool {
        let key = (
            kind,
            module.clone(),
            name.to_string(),
            suffix.to_vec(),
            aliases_left,
        );
        self.expanded.borrow_mut().insert(key)
    }
}

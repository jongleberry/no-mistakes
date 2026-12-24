//! Names that `cfg` leaves open. Every file one of them can lead to is used.
use super::{Module, Resolver};

/// A rival name as a path met it: the module, the name, the rest of the path and
/// the alias steps left.
pub(in super::super) type Expansion<'a> = (Module<'a>, String, Vec<String>, usize);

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
        if !self.plan_mode || !self.expands(module, name, suffix, aliases_left) {
            return;
        }
        for binding in self.modules.bindings_named(module, name) {
            let target = self.resolve_binding(module.clone(), binding, suffix, aliases_left);
            self.targets.borrow_mut().extend(target);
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
        let mut rivals = self.modules.rival_children(module, name).peekable();
        if rivals.peek().is_none() || !self.expands(module, name, suffix, aliases_left) {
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
        module: &Module<'a>,
        name: &str,
        suffix: &[String],
        aliases_left: usize,
    ) -> bool {
        let key = (
            module.clone(),
            name.to_string(),
            suffix.to_vec(),
            aliases_left,
        );
        self.expanded.borrow_mut().insert(key)
    }
}

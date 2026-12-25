//! Names that `cfg` leaves open. Every file one of them can lead to is used.
use super::beside::{Expansion, Kind};
use super::{Module, Resolver};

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
        if !self.plan_mode {
            return;
        }
        let key = Expansion::new(Kind::Import, module, name, suffix, aliases_left);
        self.expand(key, || {
            for binding in self.modules.bindings_named(module, name) {
                self.searched.borrow_mut().clear();
                let target = self.resolve_binding(module.clone(), binding, suffix, aliases_left);
                self.targets.borrow_mut().extend(target);
            }
            for (file, binding) in self.modules.included_imports(module, name) {
                self.searched.borrow_mut().clear();
                let known = self.targets.borrow().len();
                let target = self.resolve_binding(module.clone(), binding, suffix, aliases_left);
                self.targets.borrow_mut().extend(target);
                if self.targets.borrow().len() > known {
                    self.pass_through(file);
                }
            }
        });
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
        if rivals.is_empty() {
            return;
        }
        let key = Expansion::new(Kind::Module, module, name, suffix, aliases_left);
        self.expand(key, || {
            for rival in rivals {
                self.searched.borrow_mut().clear();
                let target = self.resolve_in(rival, suffix, aliases_left);
                self.targets.borrow_mut().extend(target);
            }
        });
    }
}

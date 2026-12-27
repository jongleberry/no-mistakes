use super::lineage::{Bindings, Classes, Kind, Lineage};
use super::{calls, imports, Reader, Stmt};
use ruff_python_ast::StmtClassDef;
use ruff_text_size::Ranged;
use std::collections::BTreeSet;

impl Lineage<'_> {
    pub(super) fn collected(&self, class: &StmtClassDef) -> bool {
        if self
            .order
            .iter()
            .find_map(|owner| imports::excluded(&owner.node.body))
            == Some(true)
        {
            return false;
        }
        if self.kind != Kind::Plain {
            return true;
        }
        class.name.starts_with("Test") && !self.order.iter().any(|owner| {
            owner.node.body.iter().any(|stmt| {
                matches!(stmt, Stmt::FunctionDef(f) if matches!(f.name.as_str(), "__init__" | "__new__"))
            })
        })
    }
}

impl Reader<'_> {
    pub(super) fn class<'a>(
        &mut self,
        lineage: &Lineage<'a>,
        classes: &mut Classes<'a>,
        mut params: bool,
        globals: &Bindings,
    ) {
        let class = lineage.order[0].node;
        let start = self.cases.checkpoint();
        let saved = self.unittest;
        self.unittest = lineage.kind != Kind::Plain;
        let enclosing = std::mem::take(&mut self.imports);

        // Marks accumulate across the MRO, even for bases not collected alone.
        for owner in &lineage.order {
            self.imports.clone_from(&owner.decorators);
            for d in &owner.node.decorator_list {
                params |= self.mark(&d.expression, false);
            }
            self.imports.clone_from(owner.scope());
            params |= self.suite_marks(&owner.node.body);
        }

        let mut shadowed = BTreeSet::new();
        for owner in &lineage.order {
            self.imports.clone_from(owner.scope());
            let outer = self.guarded;
            for (name, decl) in self.declarations(&owner.node.body, classes, Some(owner.scope())) {
                if !shadowed.insert(name) {
                    continue;
                }
                if self.ambiguous(&decl) {
                    continue;
                }
                self.guarded = outer || decl.guard.is_some();
                self.imports = decl.bindings;
                if let Stmt::FunctionDef(f) = decl.stmt {
                    if calls::pytest_hook(f)
                        || (self.unittest && calls::lifecycle(f, lineage.kind == Kind::Async))
                    {
                        self.visit_calls(f, globals);
                    } else {
                        self.function(f, params, globals, Some(class.start().to_u32()));
                    }
                } else if let Some(inner) = decl.lineage {
                    self.class(&inner, classes, params, globals);
                }
            }
            self.guarded = outer;
        }
        self.imports = enclosing;
        self.unittest = saved;
        if lineage.kind == Kind::Unknown {
            self.cases.uncertain(start, self.line(&class.name), false);
        }
    }
}

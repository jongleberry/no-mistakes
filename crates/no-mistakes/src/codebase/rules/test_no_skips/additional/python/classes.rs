use super::declarations::Candidate;
use super::lineage::{Bindings, Classes, Kind, Lineage};
use super::{calls, imports, Reader, Stmt};
use ruff_text_size::Ranged;
use std::collections::BTreeSet;

impl Lineage<'_> {
    pub(super) fn collected(&self, name: &str) -> bool {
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
        name.starts_with("Test") && !self.order.iter().any(|owner| {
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
            params |= owner.assigned.apply(self);
            self.imports.clone_from(&owner.decorators);
            for d in &owner.node.decorator_list {
                params |= self.mark(&d.expression, false);
            }
            self.imports.clone_from(owner.scope());
            params |= self.suite_marks(&owner.node.body);
        }

        let owners = lineage.order.clone();
        let mut rows = Vec::new();
        for owner in &owners {
            self.imports.clone_from(owner.scope());
            rows.push(self.declarations(&owner.node.body, classes, Some(owner.scope())));
        }

        let mut shadowed = BTreeSet::new();
        for (index, owner) in owners.iter().enumerate() {
            self.imports.clone_from(owner.scope());
            let outer = self.guarded;
            for (name, decl) in rows[index].iter().map(|(name, decl)| (*name, decl)) {
                if !shadowed.insert(name) {
                    continue;
                }
                let mut inherited = None;
                for row in &rows[index + 1..] {
                    let Some(later) = row
                        .iter()
                        .find(|entry| entry.0 == name)
                        .map(|entry| &entry.1)
                    else {
                        continue;
                    };
                    inherited = Some(
                        inherited
                            .map_or(later.candidate, |best: Candidate| best.max(later.candidate)),
                    );
                    if later.certain {
                        break;
                    }
                }
                if let Some(candidate) = inherited {
                    if candidate != Candidate::Data && (!decl.certain || decl.dynamic) {
                        self.inherited_ambiguous(decl, candidate);
                        continue;
                    }
                }
                if self.ambiguous(decl) {
                    continue;
                }
                self.guarded = outer || decl.guard.is_some();
                self.imports = decl.bindings.clone();
                if let Stmt::FunctionDef(f) = decl.stmt {
                    if decl.candidate == Candidate::Hook
                        && (calls::pytest_hook(f)
                            || (self.unittest && calls::lifecycle(f, lineage.kind == Kind::Async)))
                    {
                        self.visit_calls(f, globals);
                    } else if decl.candidate == Candidate::Test {
                        let params = params | decl.assigned.apply(self);
                        self.function(f, params, globals, Some(class.start().to_u32()));
                    }
                } else if let Some(inner) = &decl.lineage {
                    self.class(inner, classes, params, globals);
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

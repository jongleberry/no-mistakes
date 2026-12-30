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
        let mut readers: Vec<_> = lineage
            .order
            .iter()
            .map(|owner| {
                (owner.path != classes.path).then(|| {
                    let mut reader = Reader::new(
                        &self.index.modules[&owner.path].0,
                        self.index,
                        &owner.path,
                        self.collect_bodies,
                    );
                    reader.unittest = self.unittest;
                    reader.guarded = self.guarded;
                    reader
                })
            })
            .collect();
        for (owner, foreign) in lineage.order.iter().zip(&mut readers) {
            let reader = foreign.as_mut().unwrap_or(self);
            params |= owner.assigned.apply(reader);
            reader.imports.clone_from(&owner.decorators);
            for d in &owner.node.decorator_list {
                params |= reader.mark(&d.expression, false);
            }
            reader.imports.clone_from(owner.scope());
            params |= reader.suite_marks(&owner.node.body);
        }

        let owners = lineage.order.clone();
        let mut rows = Vec::new();
        for (owner, foreign) in owners.iter().zip(&mut readers) {
            let reader = foreign.as_mut().unwrap_or(self);
            reader.imports.clone_from(owner.scope());
            rows.push(reader.declarations(&owner.node.body, classes, Some(owner.scope())));
        }

        let mut shadowed = BTreeSet::new();
        for (index, owner) in owners.iter().enumerate() {
            let reader = readers[index].as_mut().unwrap_or(self);
            let globals = if owner.path == classes.path {
                globals
            } else {
                &reader.index.globals[&owner.path]
            };
            reader.imports.clone_from(owner.scope());
            let outer = reader.guarded;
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
                        reader.inherited_ambiguous(decl, candidate);
                        continue;
                    }
                }
                if reader.ambiguous(decl) {
                    continue;
                }
                reader.guarded = outer || decl.guard.is_some();
                reader.imports = decl.bindings.clone();
                if let Stmt::FunctionDef(f) = decl.stmt {
                    if decl.candidate == Candidate::Hook
                        && (calls::pytest_hook(f)
                            || (reader.unittest
                                && calls::lifecycle(f, lineage.kind == Kind::Async)))
                    {
                        reader.visit_calls(f, globals);
                    } else if decl.candidate == Candidate::Test {
                        let params = params | decl.assigned.apply(reader);
                        reader.function(
                            f,
                            params,
                            globals,
                            Some((&lineage.order[0].path, class.start().to_u32())),
                        );
                    }
                } else if let Some(inner) = &decl.lineage {
                    reader.class(inner, classes, params, globals);
                }
            }
            reader.guarded = outer;
        }
        self.imports = enclosing;
        self.unittest = saved;
        self.project_cases(lineage, classes, readers, start);
    }

    // Keep declaration diagnostics with their source, even when collection
    // depends on an unresolved base in another module.
    fn project_cases(
        &mut self,
        lineage: &Lineage<'_>,
        classes: &mut Classes<'_>,
        readers: Vec<Option<Reader<'_>>>,
        start: (usize, usize),
    ) {
        let class = lineage.order[0].node;
        for (owner, foreign) in lineage.order.iter().zip(readers) {
            if let Some(mut reader) = foreign {
                if lineage.kind == Kind::Unknown {
                    reader.cases.uncertain_skips(0);
                    if !reader.cases.bodies.is_empty() {
                        self.cases.unresolved_base(self.line(&class.name));
                        reader.cases.bodies.clear();
                    }
                }
                classes.lexed += usize::from(reader.tokens.get().is_some());
                classes.output.push((owner.path.clone(), reader.cases));
            }
        }
        if lineage.kind == Kind::Unknown {
            self.cases.uncertain(start, self.line(&class.name), false);
        } else if lineage.incomplete {
            let line = self.line(&class.name);
            self.cases.body_gaps.insert(line, "Cannot resolve all base classes. Check inherited test bodies in unresolved bases manually.");
            self.cases.skip_gaps.insert(line, "Cannot resolve all base classes. Check inherited skips in unresolved bases manually.");
        }
    }
}

//! Python decides a function's locals before executing its first statement.
//! Loop back edges need the same writes, including global and nonlocal ones.
mod traversal;
use super::{names, Scope};
use ruff_python_ast::visitor::Visitor;
use ruff_python_ast::{Expr, Stmt};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Default)]
pub(super) struct Writes<'a> {
    bound: BTreeSet<&'a str>,
    repeated: BTreeSet<&'a str>,
    globals: BTreeSet<&'a str>,
    nonlocals: BTreeSet<&'a str>,
    mutations: Vec<&'a Expr>,
    nested: bool,
    django_sibling: bool,
    only_django_siblings: bool,
    guard: Option<u32>,
    imports: Scope,
    ends: BTreeMap<&'a str, u32>,
}

impl<'a> Writes<'a> {
    pub(super) fn collect(body: &'a [Stmt]) -> Self {
        let mut writes = Self::default();
        writes.visit_body(body);
        // Sibling imports make django local, but do not compete with django.db.
        if writes.django_sibling {
            writes.only_django_siblings = !writes.bound.contains("django");
            if matches!(
                writes.imports.get("django"),
                Some((names::Binding::DjangoPackage, _))
            ) {
                writes.bound.insert("django");
            } else {
                // An alias such as `import django.db as django` binds the module.
                writes.bind("django");
            }
        }
        for target in &writes.mutations {
            names::hide_target(&mut writes.imports, target);
        }
        writes.imports.retain(|name, _| {
            !writes.repeated.contains(name.as_str()) && !writes.bound.contains("*")
        });
        writes
    }

    fn bind(&mut self, name: &'a str) {
        if !self.bound.insert(name) {
            self.repeated.insert(name);
        }
    }

    pub(super) fn exclude_locals(&self, local: &mut Scope, module: &Scope) {
        local.retain(|name, _| {
            !self.bound.contains(name.as_str()) || self.nonlocals.contains(name.as_str())
        });
        for &name in &self.globals {
            local.remove(name);
            if let Some(&proof) = module.get(name) {
                local.insert(name.to_owned(), proof);
            }
        }
    }

    // An enclosing function can replace a module binding before a nested
    // global reads it. An ordinary local shadow leaves the module untouched.
    pub(super) fn nested_globals(&self, module: &mut Scope) {
        for name in self.globals.intersection(&self.bound) {
            module.remove(*name);
        }
    }

    pub(super) fn exclude_writes(&self, names: &mut Scope) {
        for target in &self.mutations {
            // Only changes to the executor chain affect an earlier iteration.
            // Connection settings such as autocommit leave the receiver intact.
            let Expr::Attribute(attr) = target else {
                continue;
            };
            if matches!(
                attr.attr.as_str(),
                "execute"
                    | "executemany"
                    | "cursor"
                    | "connect"
                    | "connection"
                    | "db"
                    | "transaction"
            ) {
                let mut owner = attr.value.as_ref();
                while let Expr::Attribute(parent) = owner {
                    owner = &parent.value;
                }
                if let Expr::Name(name) = owner {
                    names.remove(name.id.as_str());
                }
            }
        }
        // A sibling rebinds the same package on the next iteration, but
        // can replace a module imported under the name django.
        names.retain(|name, (binding, _)| {
            !self.bound.contains(name.as_str())
                || (self.only_django_siblings
                    && name == "django"
                    && matches!(binding, names::Binding::DjangoPackage))
        });
    }

    // A missing path can leave an import unbound. It cannot supply another
    // driver when this is the only binding. Inside the guard, require the
    // function's own defining path to have seen that exact import.
    pub(super) fn inherit(
        &self,
        local: &mut Scope,
        final_names: &Scope,
        module_position: Option<u32>,
    ) {
        local.retain(|name, proof| {
            final_names.get(name) == Some(proof) || self.imports.get(name) == Some(proof)
        });
        if let Some(at) = module_position {
            for (name, &proof) in &self.imports {
                if self.ends.get(name.as_str()).is_some_and(|&end| end <= at) {
                    local.insert(name.clone(), proof);
                }
            }
        }
    }
}

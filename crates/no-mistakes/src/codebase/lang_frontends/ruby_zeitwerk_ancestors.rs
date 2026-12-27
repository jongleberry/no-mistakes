use super::{namespace_exists, qualified, resolve_nesting, zeitwerk_rel, Ancestor, App, Reads};
use std::collections::{BTreeMap, BTreeSet};

struct Edge {
    kind: Ancestor,
    base: String,
    conditional: bool,
    test: Option<String>,
}

#[derive(Default)]
pub(super) struct Hierarchy {
    bases: BTreeMap<String, Vec<Edge>>,
}

impl Hierarchy {
    pub(super) fn record(
        &mut self,
        app: &App<'_>,
        module: Option<&str>,
        info: &Reads,
        headers: bool,
    ) {
        let test = module.filter(|path| path.starts_with("spec/") || path.starts_with("test/"));
        for parent in &info.parents {
            if (parent.kind == Ancestor::Superclass) != headers {
                continue;
            }
            let mut scope = resolve_nesting(app, &parent.scope);
            let owner = if let Some(target) = &parent.receiver {
                qualified(app, &scope, target)
            } else if let Some(owner) = scope.last() {
                owner.clone()
            } else {
                continue;
            };
            if headers {
                scope.pop();
            }
            // A class header uses the outer scope. Inside the body, inherited
            // constants precede top-level ones, even for the mixin name itself.
            let names = if headers || parent.base.starts_with("::") {
                vec![(qualified(app, &scope, &parent.base), false)]
            } else {
                self.lookup(app, &scope, &parent.base, module, false, true)
            };
            for (base, optional) in names {
                self.bases.entry(owner.clone()).or_default().push(Edge {
                    kind: parent.kind,
                    base,
                    conditional: parent.conditional || optional,
                    test: test.map(str::to_owned),
                });
            }
        }
    }

    pub(super) fn sort(&mut self) {
        for bases in self.bases.values_mut() {
            bases.sort_by_key(|edge| edge.kind);
        }
    }

    pub(super) fn lookup(
        &self,
        app: &App<'_>,
        scope: &[String],
        name: &str,
        reader: Option<&str>,
        receiver: bool,
        headers_only: bool,
    ) -> Vec<(String, bool)> {
        let first = name.split("::").next().unwrap_or(name);
        let mut found = Vec::new();
        let lexical = scope.iter().rev().map(|prefix| (prefix, false));
        for (prefix, optional) in lexical.chain(self.inherited(scope, reader, headers_only)) {
            if namespace_exists(app, &zeitwerk_rel(&format!("{prefix}::{first}"))) {
                found.push((format!("{prefix}::{name}"), optional));
                if !optional {
                    return found;
                }
            }
        }
        if !receiver {
            found.push((name.to_owned(), false));
        }
        found
    }

    // Apply inclusions in source order, retaining the first position of shared
    // ancestors. An optional path must not hide a later guaranteed path.
    fn inherited<'a>(
        &'a self,
        scope: &'a [String],
        reader: Option<&str>,
        headers_only: bool,
    ) -> impl Iterator<Item = (&'a String, bool)> {
        let mut seen = BTreeSet::new();
        let mut order = Vec::new();
        let mut stack: Vec<_> = scope
            .last()
            .map(|name| (name, false, false))
            .into_iter()
            .collect();
        while let Some((base, optional, emit)) = stack.pop() {
            if emit {
                order.push((base, optional));
            } else if seen.insert((base, optional)) {
                if Some(base) != scope.last() {
                    stack.push((base, optional, true));
                }
                if let Some(bases) = self.bases.get(base) {
                    for edge in bases.iter().rev() {
                        if headers_only && edge.kind != Ancestor::Superclass {
                            continue;
                        }
                        // Application reads cannot assume any spec has loaded.
                        // Another spec may run before this reader, or independently.
                        if edge.test.is_some()
                            && reader.is_some_and(|path| path.starts_with("app/"))
                        {
                            continue;
                        }
                        let foreign = edge
                            .test
                            .as_deref()
                            .is_some_and(|path| Some(path) != reader);
                        stack.push((&edge.base, optional || foreign || edge.conditional, false));
                    }
                }
            }
        }
        order.into_iter().rev()
    }
}

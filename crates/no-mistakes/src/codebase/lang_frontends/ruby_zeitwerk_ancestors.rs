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
        providers: Option<&Self>,
    ) {
        let test = module.filter(|path| path.starts_with("spec/") || path.starts_with("test/"));
        for parent in &info.parents {
            let headers = parent.kind == Ancestor::Superclass;
            if !headers && providers.is_none() {
                continue;
            }
            let hierarchy = providers.unwrap_or(self);
            let mut scope = resolve_nesting(app, &parent.scope);
            let owners = if let Some(target) = &parent.receiver {
                if let Some(absolute) = target.strip_prefix("::") {
                    vec![(absolute.to_owned(), false)]
                } else {
                    hierarchy.lookup(app, &scope, target, module, false, true)
                }
            } else if let Some(owner) = scope.last() {
                vec![(owner.clone(), false)]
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
                hierarchy.lookup(app, &scope, &parent.base, module, false, true)
            };
            // An alternative receiver may leave even the fallback class untouched.
            let multiple = owners.len() > 1;
            for (owner, uncertain) in owners {
                let edges = self.bases.entry(owner).or_default();
                // Lookup returns the preferred name first, but later edges win.
                for (base, optional) in names.iter().rev() {
                    edges.push(Edge {
                        kind: parent.kind,
                        base: base.clone(),
                        conditional: parent.conditional || multiple || uncertain || *optional,
                        test: test.map(str::to_owned),
                    });
                }
            }
        }
    }

    pub(super) fn edge_count(&self) -> usize {
        self.bases.values().map(Vec::len).sum()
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
        resolving_mixin: bool,
    ) -> Vec<(String, bool)> {
        let first = name.split("::").next().unwrap_or(name);
        let mut found = Vec::new();
        let lexical = scope.iter().rev().map(|prefix| (prefix, false));
        for (prefix, optional) in lexical.chain(self.inherited(scope, reader, resolving_mixin)) {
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

    // A repeated include does not move a module. Keep its possible later
    // position, but only its earliest position can end the search.
    fn inherited<'a>(
        &'a self,
        scope: &'a [String],
        reader: Option<&str>,
        resolving_mixin: bool,
    ) -> impl Iterator<Item = (&'a String, bool)> {
        let mut seen = BTreeSet::new();
        let mut first = BTreeMap::new();
        let mut order = Vec::new();
        let mut stack: Vec<_> = scope
            .last()
            .map(|name| (name, Position::Certain, false))
            .into_iter()
            .collect();
        while let Some((base, position, emit)) = stack.pop() {
            if emit {
                let earliest = *first.entry(base).or_insert(order.len());
                order.push((base, true));
                if position == Position::Certain {
                    order[earliest].1 = false;
                }
            } else if seen.insert((base, position)) {
                if Some(base) != scope.last() {
                    stack.push((base, position, true));
                }
                if let Some(bases) = self.bases.get(base) {
                    for group in bases.chunk_by(|a, b| a.kind == b.kind).rev() {
                        // A foreign spec can run on either side of this file.
                        // Visit both extremes, independently of filename order.
                        for pass in [Position::Late, Position::Certain, Position::Early] {
                            for edge in group.iter().rev() {
                                if let Some(next) = edge.position(reader, position, pass) {
                                    // A mixin can supply a later mixin's name. Reopened
                                    // classes may load in either order, so retain the fallback.
                                    let next =
                                        if resolving_mixin && edge.kind != Ancestor::Superclass {
                                            Position::Conditional
                                        } else {
                                            next
                                        };
                                    stack.push((&edge.base, next, false));
                                }
                            }
                        }
                    }
                }
            }
        }
        order.into_iter().rev()
    }
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Position {
    Certain,
    Conditional,
    Early,
    Late,
}

impl Edge {
    fn position(&self, reader: Option<&str>, parent: Position, pass: Position) -> Option<Position> {
        if self
            .test
            .as_deref()
            .is_some_and(|path| Some(path) != reader)
        {
            if reader.is_some_and(|path| path.starts_with("app/")) || pass == Position::Certain {
                return None;
            }
            return Some(pass);
        }
        if pass != Position::Certain {
            return None;
        }
        Some(if self.conditional && parent == Position::Certain {
            Position::Conditional
        } else {
            parent
        })
    }
}

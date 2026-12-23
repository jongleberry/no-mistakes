mod classify;

use super::{Def, ItemScope, ModuleItems};
use classify::exports;

/// How a static gives up its client.
#[derive(Clone, Copy, PartialEq)]
pub(in crate::rust) enum Access {
    /// The client, a reference to it or a `LazyLock` that dereferences to it.
    Direct,
    /// A cell that hands out the client once it is filled.
    Once,
}

#[derive(Clone, PartialEq)]
pub(in crate::rust) enum Res {
    Static(Access),
    /// A function of this file. `accessor` when it returns the client or a
    /// reference to it; `id` only when there is just one such function.
    Function {
        accessor: bool,
        id: Option<usize>,
    },
    Module(Vec<String>),
    /// A path that leaves the file.
    External(Vec<String>),
}

/// Where a path is written: its inline module and enclosing blocks.
#[derive(Clone, Copy)]
struct At<'a> {
    module: &'a [String],
    blocks: &'a [ItemScope],
    depth: u8,
}

/// Libraries whose globs cannot supply a static or an accessor of this file.
const LIBRARIES: [&str; 3] = ["std", "core", "aws_sdk_dynamodb"];

impl ModuleItems {
    pub(in crate::rust) fn resolve(
        &self,
        path: &[String],
        module: &[String],
        blocks: &[ItemScope],
    ) -> Option<Res> {
        let at = At {
            module,
            blocks,
            depth: 0,
        };
        self.path(path, at, true)
    }

    fn path(&self, path: &[String], at: At<'_>, through_globs: bool) -> Option<Res> {
        if at.depth > 8 {
            return None;
        }
        let supers = path.iter().take_while(|s| *s == "super").count();
        let (mut found, rest) = match path.first()?.as_str() {
            // The crate root may be another file.
            "crate" | "Self" => return None,
            "self" => (Res::Module(at.module.to_vec()), &path[1..]),
            "super" => {
                let keep = at.module.len().checked_sub(supers)?;
                (Res::Module(at.module[..keep].to_vec()), &path[supers..])
            }
            first => (self.name(first, at, through_globs)?, &path[1..]),
        };
        for segment in rest {
            found = match found {
                Res::Module(module) => {
                    let inside = At {
                        module: &module,
                        blocks: &[],
                        depth: at.depth + 1,
                    };
                    let scope = self.0.get(&module.join("::"))?;
                    self.declared(scope, segment, inside, true)??
                }
                Res::External(mut external) => {
                    external.push(segment.clone());
                    Res::External(external)
                }
                _ => return None,
            };
        }
        Some(found)
    }

    /// A bare name: blocks from the innermost out, then the module, then a crate.
    fn name(&self, name: &str, at: At<'_>, through_globs: bool) -> Option<Res> {
        for end in (1..=at.blocks.len()).rev() {
            let scope = &at.blocks[end - 1];
            let inner = At {
                blocks: &at.blocks[..end],
                ..at
            };
            if let Some(found) = self.declared(scope, name, inner, through_globs) {
                return found;
            }
            let unknown_glob = |glob: &Vec<String>| {
                let root = glob.first().map(String::as_str);
                !LIBRARIES.iter().any(|library| root == Some(library))
                    && !matches!(self.path(glob, inner, false), Some(Res::Module(_)))
            };
            if through_globs && scope.globs.iter().any(unknown_glob) {
                return None;
            }
        }
        let outer = At { blocks: &[], ..at };
        let scope = self.0.get(&at.module.join("::"));
        scope
            .and_then(|scope| self.declared(scope, name, outer, through_globs))
            .unwrap_or_else(|| Some(Res::External(vec![name.to_owned()])))
    }

    /// `None` when the scope does not supply the name, `Some(None)` when it
    /// does but what it names is unknown or its candidates disagree.
    fn declared(
        &self,
        scope: &ItemScope,
        name: &str,
        at: At<'_>,
        through_globs: bool,
    ) -> Option<Option<Res>> {
        let at = At {
            depth: at.depth + 1,
            ..at
        };
        if at.depth > 8 {
            return Some(None);
        }
        let mut candidates: Vec<Option<Res>> = Vec::new();
        if let Some(defs) = scope.names.get(name) {
            candidates.extend(defs.iter().map(|def| self.definition(def, name, at)));
        } else if through_globs {
            for glob in &scope.globs {
                match self.path(glob, at, false) {
                    Some(Res::Module(module)) => {
                        let inside = At {
                            module: &module,
                            blocks: &[],
                            ..at
                        };
                        let target = self.0.get(&module.join("::"));
                        candidates
                            .extend(target.and_then(|s| self.declared(s, name, inside, true)));
                    }
                    Some(Res::External(mut path)) if exports(&path, name) => {
                        path.push(name.to_owned());
                        candidates.push(Some(Res::External(path)));
                    }
                    _ => {}
                }
            }
        }
        let first = candidates.first()?.clone();
        Some(first.and_then(|first| candidates.iter().try_fold(first, agree)))
    }

    fn definition(&self, def: &Def, name: &str, at: At<'_>) -> Option<Res> {
        match def {
            Def::Static(ty) => {
                let access = self.static_access(ty.as_ref()?, at);
                access.map(Res::Static)
            }
            Def::Function(returned, generics, id) => Some(Res::Function {
                accessor: returned
                    .as_ref()
                    .is_some_and(|ty| self.is_client(ty, at, generics)),
                id: Some(*id),
            }),
            Def::Module => {
                let module = [at.module, &[name.to_owned()]].concat();
                at.blocks.is_empty().then_some(Res::Module(module))
            }
            // `use aws_sdk_dynamodb;` names the crate itself.
            Def::Import(path) if path.len() == 1 && path[0] == name => {
                Some(Res::External(path.clone()))
            }
            Def::Import(path) => self.path(path, at, false),
            Def::Other => None,
        }
    }
}

/// What two candidates of one name agree on.
fn agree(first: Res, other: &Option<Res>) -> Option<Res> {
    match (first, other.as_ref()?) {
        (first, other) if first == *other => Some(first),
        (Res::Function { accessor, .. }, Res::Function { accessor: same, .. })
            if accessor == *same =>
        {
            Some(Res::Function { accessor, id: None })
        }
        _ => None,
    }
}

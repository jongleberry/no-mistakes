use super::super::super::syntax::{AliasArgument, DeclKind};
use super::super::names::Names;
use super::{Found, Kind, Trace};
use crate::fx::{fx_map, fx_set, FxHashMap, FxHashSet};

pub(super) type Owner<'a> = (usize, &'a str);
pub(super) type Instance<'a> = (Owner<'a>, Option<&'a str>);

#[derive(Default)]
struct Alternatives<'a> {
    concrete: bool,
    targets: Vec<(Owner<'a>, AliasArgument<&'a str>)>,
}

pub(super) struct Aliases<'a>(FxHashMap<Owner<'a>, Alternatives<'a>>);

// Only compare built-in types and the prelude String when nothing in this
// module can shadow them. Other names can refer to the same type through
// different aliases or imports, or stand for const arguments.
pub(super) fn known_argument<'a>(
    names: &Names<'_>,
    node: usize,
    argument: Option<&'a str>,
) -> Option<&'a str> {
    let name = argument?;
    let module = &names.nodes[node];
    if module.opaque_item || !module.globs.is_empty() || module.names.contains_key(name) {
        return None;
    }
    match name {
        "bool" | "char" | "str" | "String" | "f32" | "f64" | "i8" | "i16" | "i32" | "i64"
        | "i128" | "isize" | "u8" | "u16" | "u32" | "u64" | "u128" | "usize" => Some(name),
        _ => None,
    }
}

impl<'a> Aliases<'a> {
    pub(super) fn new(names: &Names<'a>) -> Self {
        let mut aliases: FxHashMap<Owner, Alternatives> = fx_map();
        for (&file, parsed) in &names.parsed {
            let Some(mounts) = names.mounts.get(file) else {
                continue;
            };
            for (alias, path, argument) in &parsed.type_aliases {
                if path.block.is_some() {
                    continue;
                }
                for &node in mounts.get(&path.scope).into_iter().flatten() {
                    let step = match argument {
                        AliasArgument::Forward => AliasArgument::Forward,
                        AliasArgument::Replace(name) => {
                            AliasArgument::Replace(known_argument(names, node, name.as_deref()))
                        }
                    };
                    let hits = Trace::new(names).resolve(node, file, path, Kind::Other);
                    for hit in hits.into_iter().flatten() {
                        if let Found::Item(_, name, owner) = hit {
                            aliases
                                .entry((node, alias))
                                .or_default()
                                .targets
                                .push(((owner, name), step));
                        }
                    }
                }
            }
        }
        // A different cfg can give the same module and spelling a concrete
        // declaration. Keep it even when an alias also leads elsewhere.
        for (&file, parsed) in &names.parsed {
            let Some(mounts) = names.mounts.get(file) else {
                continue;
            };
            for decl in parsed.decls.iter().filter(|d| d.kind == DeclKind::Concrete) {
                for &node in mounts.get(&decl.scope).into_iter().flatten() {
                    if let Some(entry) = aliases.get_mut(&(node, decl.name.as_str())) {
                        entry.concrete = true;
                    }
                }
            }
        }
        Self(aliases)
    }

    pub(super) fn walk(&self, start: Instance<'a>) -> Walk<'_, 'a> {
        Walk {
            aliases: self,
            current: Some(start),
            pending: Vec::new(),
            seen: fx_set(),
        }
    }
}

pub(super) struct Walk<'b, 'a> {
    aliases: &'b Aliases<'a>,
    current: Option<Instance<'a>>,
    pending: Vec<Instance<'a>>,
    pub(super) seen: FxHashSet<Instance<'a>>,
}

impl<'a> Iterator for Walk<'_, 'a> {
    type Item = Instance<'a>;

    fn next(&mut self) -> Option<Self::Item> {
        loop {
            let (owner, arg) = self.current.take().or_else(|| self.pending.pop())?;
            let Some(entry) = self.aliases.0.get(&owner) else {
                return Some((owner, arg));
            };
            if self.seen.insert((owner, arg)) {
                self.pending
                    .extend(entry.targets.iter().map(|&(next, step)| {
                        let argument = match step {
                            AliasArgument::Forward => arg,
                            AliasArgument::Replace(value) => value,
                        };
                        (next, argument)
                    }));
                if entry.concrete {
                    return Some((owner, arg));
                }
            }
        }
    }
}

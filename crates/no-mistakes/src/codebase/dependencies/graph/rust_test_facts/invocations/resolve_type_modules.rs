use super::resolve_index::{Module, RustCallIndex};
use super::resolve_state::ResolveState;
use super::resolve_type_paths::{TypeLookup, TypeTarget};
use super::resolve_visibility::{ModuleLookupInput, RustVisibilityCheck};

impl RustCallIndex<'_> {
    /// Walk a path down from one module.
    pub(super) fn type_in_module(
        &self,
        input: ModuleLookupInput<'_>,
        segments: &[String],
        depth: usize,
        state: &mut ResolveState,
    ) -> TypeLookup {
        if depth == 0 {
            return TypeLookup::Undecided;
        }
        let mut current: Module = (input.file.to_path_buf(), input.mod_path.to_vec());
        for (idx, name) in segments.iter().enumerate() {
            let children = self.child_modules(&current.0, &current.1, name);
            match children.as_slice() {
                [] => {}
                [child] => {
                    current = child.clone();
                    continue;
                }
                many => {
                    return self.agreed_type(input, many, &segments[idx + 1..], depth, state);
                }
            }
            let here = ModuleLookupInput {
                file: &current.0,
                mod_path: &current.1,
                ..input
            };
            let rest = &segments[idx + 1..];
            let blocks = self
                .files
                .get(here.file)
                .map(|p| self.module_blocks(p, here.mod_path))
                .unwrap_or_default();
            if blocks.len() > 1 {
                let lookups = blocks
                    .into_iter()
                    .map(|block| {
                        state.glob_branch(|state| {
                            self.type_item_in_block(here, Some(block), name, rest, depth, state)
                        })
                    })
                    .collect();
                return merge_type_lookups(lookups);
            }
            return self.type_item_in_block(here, None, name, rest, depth, state);
        }
        TypeLookup::Found(TypeTarget::Modules(vec![current]))
    }

    fn type_item_in_block(
        &self,
        here: ModuleLookupInput<'_>,
        block_filter: Option<usize>,
        name: &str,
        rest: &[String],
        depth: usize,
        state: &mut ResolveState,
    ) -> TypeLookup {
        if let Some(found) = self.declared_type(here, name) {
            return if rest.is_empty() {
                TypeLookup::Found(found)
            } else {
                TypeLookup::Undecided
            };
        }
        let use_entry = match block_filter {
            Some(block) => self.block_use(here, block, name),
            None => self.module_uses(here, name).into_iter().next(),
        };
        if let Some((binding, check)) = use_entry {
            if check == RustVisibilityCheck::Hidden {
                return TypeLookup::Missing;
            }
            if check == RustVisibilityCheck::Undecided || !state.enter_use(binding) {
                return TypeLookup::Undecided;
            }
            let result = self.expand_type_use(here.file, binding, rest, depth, state);
            state.exit_use(binding);
            return match result {
                TypeLookup::Missing | TypeLookup::External => TypeLookup::Undecided,
                other => other,
            };
        }
        let globs = match block_filter {
            Some(block) => self.block_globs(here, block),
            None => self.module_globs(here),
        };
        match self.type_in_globs(here, &globs, &name.to_string(), depth, state) {
            TypeLookup::Found(TypeTarget::Modules(mods)) if !rest.is_empty() => {
                self.agreed_type(here, &mods, rest, depth, state)
            }
            TypeLookup::Found(_) if !rest.is_empty() => TypeLookup::Undecided,
            other => other,
        }
    }

    /// A type that the module declares and the viewer can see. Two `cfg`
    /// versions of an enum give the variants of both.
    fn declared_type(&self, input: ModuleLookupInput<'_>, name: &str) -> Option<TypeTarget> {
        let parsed = self.files.get(input.file)?;
        let owner = (input.file, input.mod_path);
        let declared = parsed.types.iter().any(|(m, n, visibility)| {
            m == input.mod_path
                && n == name
                && (!input.gated
                    || self.visible_from(input.viewer, owner, visibility)
                        != RustVisibilityCheck::Hidden)
        });
        let mut enums = parsed
            .enums
            .iter()
            .filter(|(m, n, _)| m == input.mod_path && n == name)
            .peekable();
        declared.then(|| match enums.peek() {
            Some(_) => TypeTarget::Enum(enums.flat_map(|(_, _, v)| v.clone()).collect()),
            None => TypeTarget::Item,
        })
    }
}

pub(super) fn merge_type_lookups(mut lookups: Vec<TypeLookup>) -> TypeLookup {
    if lookups.is_empty() {
        return TypeLookup::Undecided;
    }
    if lookups.iter().all(|l| matches!(l, TypeLookup::Missing)) {
        return TypeLookup::Missing;
    }
    if lookups.iter().all(|l| matches!(l, TypeLookup::External)) {
        return TypeLookup::External;
    }
    if lookups
        .iter()
        .all(|l| matches!(l, TypeLookup::Found(TypeTarget::Modules(_))))
    {
        let mut modules: Vec<Module> = lookups
            .into_iter()
            .flat_map(|l| match l {
                TypeLookup::Found(TypeTarget::Modules(mods)) => mods,
                _ => Vec::new(),
            })
            .collect();
        modules.sort();
        modules.dedup();
        return TypeLookup::Found(TypeTarget::Modules(modules));
    }
    if lookups.iter().all(|l| matches!(l, TypeLookup::Found(_)))
        && lookups.windows(2).all(|p| match (&p[0], &p[1]) {
            (TypeLookup::Found(a), TypeLookup::Found(b)) => a == b,
            _ => false,
        })
    {
        return lookups.pop().unwrap_or(TypeLookup::Undecided);
    }
    TypeLookup::Undecided
}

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
            if let Some(found) = self.declared_type(here, name) {
                return if rest.is_empty() {
                    TypeLookup::Found(found)
                } else {
                    TypeLookup::Undecided
                };
            }
            if let Some((binding, check)) = self.module_use(here, name) {
                if check == RustVisibilityCheck::Hidden {
                    return TypeLookup::Missing;
                }
                if check == RustVisibilityCheck::Undecided || !state.enter_use(binding) {
                    return TypeLookup::Undecided;
                }
                let result = self.expand_type_use(&current.0, binding, rest, depth, state);
                state.exit_use(binding);
                return match result {
                    TypeLookup::Missing => TypeLookup::Undecided,
                    other => other,
                };
            }
            match self.type_in_globs(here, &self.module_globs(here), name, depth, state) {
                TypeLookup::Found(TypeTarget::Module(module)) => current = module,
                TypeLookup::Found(_) if !rest.is_empty() => return TypeLookup::Undecided,
                other => return other,
            }
        }
        TypeLookup::Found(TypeTarget::Module(current))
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

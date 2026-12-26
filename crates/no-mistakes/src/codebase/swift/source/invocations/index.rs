use super::modules::Modules;
use super::types::{SwiftCallableDecl, SwiftLocalKind};
use crate::codebase::swift::{SwiftFactMap, SwiftFileFacts};
use crate::fx::{fx_map, FxHashMap};
use std::path::Path;

type Table<'a, T> = FxHashMap<usize, FxHashMap<&'a str, Vec<T>>>;
type Properties<'a> =
    FxHashMap<usize, FxHashMap<&'a str, FxHashMap<&'a str, Vec<(usize, Option<(usize, String)>)>>>>;
type Decl<'a> = (
    &'a Path,
    &'a SwiftCallableDecl,
    Owner,
    std::borrow::Cow<'a, [super::signature::Parameter]>,
);

#[derive(Clone, Copy)]
pub(super) enum Owner {
    Nominal(usize),
    External,
    Unresolved,
}

pub(super) struct Index<'a> {
    pub modules: Modules<'a>,
    pub(super) decls: Table<'a, Decl<'a>>,
    pub(super) types: Table<'a, (&'a Path, &'a super::types::Dispatch)>,
    pub(super) properties: Properties<'a>,
}

impl<'a> Index<'a> {
    pub fn new(facts: &'a SwiftFactMap) -> Self {
        let modules = Modules::new(facts);
        let mut index = Self {
            modules,
            decls: fx_map(),
            types: fx_map(),
            properties: fx_map(),
        };
        for file in facts.files.values() {
            for &id in index.modules.owners(file) {
                for (ty, dispatch) in &file.invocations.type_decls {
                    index
                        .types
                        .entry(id)
                        .or_default()
                        .entry(ty)
                        .or_default()
                        .push((&file.path, dispatch));
                }
            }
        }
        let aliases = super::aliases::Aliases::new(facts, &index.modules);
        for file in facts.files.values() {
            for i in 0..index.modules.owners(file).len() {
                let id = index.modules.owners(file)[i];
                index.add_file(file, id, &aliases);
            }
        }
        index
    }

    fn add_file(
        &mut self,
        file: &'a SwiftFileFacts,
        id: usize,
        aliases: &super::aliases::Aliases<'a>,
    ) {
        let visible = self.modules.visible(file, id);
        self.add_properties(file, id, &visible);
        for decl in &file.invocations.decls {
            let owner = decl.owner_type.as_deref().map_or(Owner::Unresolved, |ty| {
                let ids = self.modules.for_symbol(file, &visible, ty);
                match self.type_owner(&ids, ty) {
                    Some(id) => Owner::Nominal(id),
                    None if decl.extension_member && !self.has_type(&ids, ty) => Owner::External,
                    None => Owner::Unresolved,
                }
            });
            let params = aliases.bind(self, file, &visible, &decl.params);
            self.decls
                .entry(id)
                .or_default()
                .entry(&decl.base)
                .or_default()
                .push((&file.path, decl, owner, params));
        }
    }

    fn add_properties(&mut self, file: &'a SwiftFileFacts, id: usize, visible: &[usize]) {
        let facts = &file.invocations;
        let aliases =
            crate::codebase::lang_frontends::native_syntax_gaps::ScopedBindingIndex::build(
                &facts.typealiases,
                |t| Some((t.block_id, t.alias.as_str())),
            );
        for local in facts.locals.iter().filter(|l| l.is_member) {
            let (Some(ty), SwiftLocalKind::Value { type_name }) =
                (facts.type_blocks.get(&local.block_id), &local.kind)
            else {
                continue;
            };
            let Some(nominal) = self.file_type_owner(file, visible, ty) else {
                continue;
            };
            let binding = type_name.as_deref().and_then(|raw| {
                let expanded =
                    super::resolve_helpers::expand_typealias(facts, &aliases, local.block_id, raw);
                if let Some((module, name)) = expanded.split_once('.') {
                    if let Some(&owner) = visible.iter().find(|&&v| self.modules.name(v) == module)
                    {
                        return Some((owner, name.to_owned()));
                    }
                }
                self.file_type_owner(file, visible, &expanded)
                    .map(|owner| (owner, expanded))
            });
            self.properties
                .entry(nominal)
                .or_default()
                .entry(ty)
                .or_default()
                .entry(&local.name)
                .or_default()
                .push((id, binding));
        }
    }

    pub(super) fn file_type_owner(
        &self,
        file: &SwiftFileFacts,
        visible: &[usize],
        ty: &str,
    ) -> Option<usize> {
        self.type_owner(&self.modules.for_symbol(file, visible, ty), ty)
    }

    pub(super) fn has_type(&self, ids: &[usize], ty: &str) -> bool {
        ids.iter().any(|id| {
            self.types
                .get(id)
                .is_some_and(|types| types.contains_key(ty))
        })
    }

    pub(super) fn type_owner(&self, visible: &[usize], ty: &str) -> Option<usize> {
        let mut ids = visible.iter().copied().filter(|&id| {
            self.types
                .get(&id)
                .is_some_and(|types| types.contains_key(ty))
        });
        let first = ids.next()?;
        (first == visible[0] || ids.next().is_none()).then_some(first)
    }
}

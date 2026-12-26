use super::modules::Modules;
use super::types::{SwiftCallableDecl, SwiftLocalKind};
use crate::codebase::swift::{SwiftFactMap, SwiftFileFacts};
use crate::fx::{fx_map, FxHashMap};
use std::path::Path;

type Table<'a, T> = FxHashMap<usize, FxHashMap<&'a str, Vec<T>>>;
type Properties<'a> =
    FxHashMap<usize, FxHashMap<&'a str, FxHashMap<&'a str, Vec<Option<&'a str>>>>>;
type Decl<'a> = (&'a Path, &'a SwiftCallableDecl, Option<usize>);

pub(super) struct Index<'a> {
    pub modules: Modules<'a>,
    pub(super) decls: Table<'a, Decl<'a>>,
    pub(super) types: Table<'a, (&'a Path, bool)>,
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
            let Some(id) = index.modules.owner(file) else {
                continue;
            };
            for (ty, dynamic) in &file.invocations.type_decls {
                index
                    .types
                    .entry(id)
                    .or_default()
                    .entry(ty)
                    .or_default()
                    .push((&file.path, *dynamic));
            }
            for local in file.invocations.locals.iter().filter(|l| l.is_member) {
                if let (Some(ty), SwiftLocalKind::Value { type_name }) = (
                    file.invocations.type_blocks.get(&local.block_id),
                    &local.kind,
                ) {
                    index
                        .properties
                        .entry(id)
                        .or_default()
                        .entry(ty)
                        .or_default()
                        .entry(&local.name)
                        .or_default()
                        .push(type_name.as_deref());
                }
            }
        }
        for file in facts.files.values() {
            index.add_file(file);
        }
        index
    }

    fn add_file(&mut self, file: &'a SwiftFileFacts) {
        let Some(id) = self.modules.owner(file) else {
            return;
        };
        let visible = self.modules.visible(file, id);
        for decl in &file.invocations.decls {
            let owner = decl
                .owner_type
                .as_deref()
                .and_then(|ty| self.type_owner(&visible, ty));
            self.decls
                .entry(id)
                .or_default()
                .entry(&decl.base)
                .or_default()
                .push((&file.path, decl, owner));
        }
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

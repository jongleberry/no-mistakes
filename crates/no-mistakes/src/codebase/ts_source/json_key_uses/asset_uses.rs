use super::record_lookup::RecordLookup;
use crate::codebase::ts_resolver::normalize_path;
use oxc_ast::ast::{ImportDeclarationSpecifier, Program, Statement};
use oxc_syntax::symbol::SymbolId;
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::path::{Path, PathBuf};

#[derive(Debug, Default)]
pub struct AssetUses(BTreeMap<PathBuf, AssetAccess>);

#[derive(Debug, Default)]
struct AssetAccess {
    accessors: BTreeSet<(String, SymbolId)>,
    untraced: bool,
    lookup: Option<RecordLookup>,
}

impl AssetUses {
    pub fn record_lookup(&self, asset: &Path) -> Option<&RecordLookup> {
        self.0.get(asset)?.lookup.as_ref()
    }

    pub fn read_by(&self, asset: &Path, symbol: SymbolId) -> bool {
        self.0.get(asset).is_some_and(|access| {
            access
                .accessors
                .iter()
                .any(|(_, binding)| *binding == symbol)
        })
    }

    pub fn traced_by(&self, asset: &Path, accessors: &HashSet<String>) -> bool {
        self.0.get(asset).is_some_and(|access| {
            !access.untraced
                && !access.accessors.is_empty()
                && access
                    .accessors
                    .iter()
                    .all(|(name, _)| accessors.contains(name))
        })
    }
}

pub(super) struct AssetBindings<'a> {
    importer: &'a Path,
    tracked: &'a HashSet<PathBuf>,
    bindings: HashMap<SymbolId, PathBuf>,
    uses: AssetUses,
}

impl<'a> AssetBindings<'a> {
    pub(super) fn new(
        importer: &'a Path,
        tracked: &'a HashSet<PathBuf>,
        program: &Program<'a>,
    ) -> Self {
        let mut bindings = Self {
            importer,
            tracked,
            bindings: HashMap::new(),
            uses: AssetUses::default(),
        };
        for statement in &program.body {
            let Statement::ImportDeclaration(import) = statement else {
                continue;
            };
            let Some(asset) = bindings.local_json(import.source.value.as_str()) else {
                continue;
            };
            for specifier in import.specifiers.iter().flatten() {
                let local = match specifier {
                    ImportDeclarationSpecifier::ImportSpecifier(specifier) => &specifier.local,
                    ImportDeclarationSpecifier::ImportDefaultSpecifier(specifier) => {
                        &specifier.local
                    }
                    ImportDeclarationSpecifier::ImportNamespaceSpecifier(specifier) => {
                        &specifier.local
                    }
                };
                bindings.bindings.insert(local.symbol_id(), asset.clone());
            }
        }
        bindings
    }

    pub(super) fn reference(
        &mut self,
        symbol: SymbolId,
        accessor: Option<(&str, SymbolId)>,
        lookup: impl FnOnce(&Path, SymbolId) -> Option<RecordLookup>,
    ) {
        let Some(asset) = self.bindings.get(&symbol) else {
            return;
        };
        let access = self.uses.0.entry(asset.clone()).or_default();
        if let Some((name, binding)) = accessor {
            let observed = lookup(self.importer, binding);
            if access.accessors.is_empty() {
                access.lookup = observed;
            } else if access.lookup != observed {
                access.lookup = None;
            }
            access.accessors.insert((name.to_owned(), binding));
        } else {
            access.untraced = true;
        }
    }

    pub(super) fn opaque_source(&mut self, source: Option<&str>) {
        if let Some(asset) = self.local_json(source) {
            self.uses.0.entry(asset).or_default().untraced = true;
        }
    }

    pub(super) fn finish(self) -> AssetUses {
        self.uses
    }

    // The graph establishes the dependency. This only associates a syntactically
    // explicit JSON import with its reference evidence in the same file.
    fn local_json(&self, source: Option<&str>) -> Option<PathBuf> {
        let source = source?;
        if !source.ends_with(".json") || !(source.starts_with('.') || source.starts_with('/')) {
            return None;
        }
        let asset = normalize_path(&self.importer.parent()?.join(source));
        self.tracked.contains(&asset).then_some(asset)
    }
}

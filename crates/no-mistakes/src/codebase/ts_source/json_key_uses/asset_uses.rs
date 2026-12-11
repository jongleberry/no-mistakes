use crate::codebase::ts_resolver::normalize_path;
use oxc_ast::ast::{ImportDeclarationSpecifier, Program, Statement};
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::path::{Path, PathBuf};

#[derive(Debug, Default)]
pub struct AssetUses(BTreeMap<PathBuf, AssetAccess>);

#[derive(Debug, Default)]
struct AssetAccess {
    accessors: BTreeSet<String>,
    untraced: bool,
}

impl AssetUses {
    pub fn traced_by(&self, asset: &Path, accessors: &HashSet<String>) -> bool {
        self.0.get(asset).is_some_and(|access| {
            !access.untraced
                && !access.accessors.is_empty()
                && access.accessors.iter().all(|name| accessors.contains(name))
        })
    }
}

pub(super) struct AssetBindings<'a> {
    importer: &'a Path,
    tracked: &'a HashSet<PathBuf>,
    bindings: HashMap<&'a str, PathBuf>,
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
                bindings.bindings.insert(local.name.as_str(), asset.clone());
            }
        }
        bindings
    }

    pub(super) fn reference(&mut self, name: &str, accessor: Option<&str>) {
        let Some(asset) = self.bindings.get(name) else {
            return;
        };
        let access = self.uses.0.entry(asset.clone()).or_default();
        if let Some(accessor) = accessor {
            access.accessors.insert(accessor.to_string());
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

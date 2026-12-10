use crate::codebase::check_facts::{CheckFactMap, CheckFileFacts};
use crate::codebase::dependencies::graph::{DepGraph, ImportTarget};
use crate::codebase::testing_analysis::reliability::playwright_provenance::ImportRef;
use crate::fx::FxHashSet;
use crate::playwright::test_flow::Class;
use std::path::Path;

pub(super) struct Modules<'a> {
    pub facts: &'a CheckFactMap,
    pub graph: &'a DepGraph,
}

enum Export<'a> {
    Test,
    Expect,
    Local(&'a Path, &'a CheckFileFacts, &'a str),
}

impl Export<'_> {
    fn same_binding(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Test, Self::Test) | (Self::Expect, Self::Expect) => true,
            (Self::Local(left, _, left_name), Self::Local(right, _, right_name)) => {
                left == right && left_name == right_name
            }
            _ => false,
        }
    }
}

#[derive(Default)]
struct ExportSearch<'a> {
    active: FxHashSet<(&'a Path, String)>,
    visits: usize,
}

type Resolution<'a> = Result<Option<Export<'a>>, ()>;

impl<'a> Modules<'a> {
    pub fn registrar(&self, importer: &'a Path, import: &ImportRef) -> bool {
        let mut search = ExportSearch::default();
        let mut next = self.import(importer, &import.specifier, &import.name, &mut search);
        while let Ok(Some(export)) = next {
            match export {
                Export::Test => return true,
                Export::Expect => return false,
                Export::Local(file, facts, name) => {
                    let Some(initializer) = facts
                        .fixture_initializers
                        .as_ref()
                        .and_then(|fixtures| fixtures.values.get(name))
                    else {
                        return false;
                    };
                    if !initializer.wrappers.is_empty() {
                        return false;
                    }
                    next = self.import(
                        file,
                        &initializer.import.specifier,
                        &initializer.import.name,
                        &mut search,
                    );
                }
            }
        }
        false
    }

    pub fn expect(&self, importer: &'a Path, import: &ImportRef) -> bool {
        matches!(
            self.import(
                importer,
                &import.specifier,
                &import.name,
                &mut ExportSearch::default()
            ),
            Ok(Some(Export::Expect))
        )
    }

    pub fn class(&self, importer: &'a Path, import: &ImportRef) -> Option<(&'a Path, &'a Class)> {
        let Export::Local(file, facts, name) = self
            .import(
                importer,
                &import.specifier,
                &import.name,
                &mut ExportSearch::default(),
            )
            .ok()??
        else {
            return None;
        };
        Some((
            file,
            facts.playwright_test_flow.as_ref()?.classes.get(name)?,
        ))
    }

    fn import(
        &self,
        importer: &'a Path,
        specifier: &str,
        name: &str,
        search: &mut ExportSearch<'a>,
    ) -> Resolution<'a> {
        if specifier == "@playwright/test" {
            return Ok(match name {
                "test" => Some(Export::Test),
                "expect" => Some(Export::Expect),
                _ => None,
            });
        }
        let Some(ImportTarget::File(file)) = self.graph.import_target(importer, specifier) else {
            return Err(());
        };
        if search.active.len() >= 32 || search.visits >= 128 {
            return Err(());
        }
        let key = (file.as_path(), name.to_string());
        if !search.active.insert(key.clone()) {
            return Ok(None);
        }
        search.visits += 1;
        let export = self.export(file, name, search);
        search.active.remove(&key);
        export
    }

    fn export(&self, file: &'a Path, name: &str, search: &mut ExportSearch<'a>) -> Resolution<'a> {
        let facts = self.facts.ts.get(file).ok_or(())?;
        if let Some(binding) = facts
            .ts
            .exported_bindings
            .iter()
            .find(|binding| binding.exported == name)
        {
            if let Some(specifier) = &binding.specifier {
                return self.import(file, specifier, &binding.local, search);
            }
            if let Some(import) = facts
                .ts
                .imported_bindings
                .iter()
                .find(|import| !import.is_type_only && import.local == binding.local)
            {
                return self.import(file, &import.specifier, &import.imported, search);
            }
            return Ok(Some(Export::Local(file, facts, &binding.local)));
        }
        if name == "default" {
            return Ok(None);
        }
        let mut binding = None;
        for specifier in &facts.ts.star_reexport_specifiers {
            let Some(next) = self.import(file, specifier, name, search)? else {
                continue;
            };
            if let Some(previous) = &binding {
                if !next.same_binding(previous) {
                    return Err(());
                }
            } else {
                binding = Some(next);
            }
        }
        Ok(binding)
    }
}

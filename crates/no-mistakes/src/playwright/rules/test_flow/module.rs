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
    PlaywrightTest,
    Local(&'a Path, &'a CheckFileFacts, &'a str),
}

impl<'a> Modules<'a> {
    pub fn registrar(&self, importer: &'a Path, import: &ImportRef) -> bool {
        let mut seen = FxHashSet::default();
        let mut next = self.import(importer, &import.specifier, &import.name, &mut seen);
        while let Some(export) = next {
            match export {
                Export::PlaywrightTest => return true,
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
                        &mut seen,
                    );
                }
            }
        }
        false
    }

    pub fn class(&self, importer: &'a Path, import: &ImportRef) -> Option<(&'a Path, &'a Class)> {
        let Export::Local(file, facts, name) = self.import(
            importer,
            &import.specifier,
            &import.name,
            &mut FxHashSet::default(),
        )?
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
        seen: &mut FxHashSet<(&'a Path, String)>,
    ) -> Option<Export<'a>> {
        if specifier == "@playwright/test" && name == "test" {
            return Some(Export::PlaywrightTest);
        }
        let ImportTarget::File(file) = self.graph.import_target(importer, specifier)? else {
            return None;
        };
        self.export(file, name, seen)
    }

    fn export(
        &self,
        file: &'a Path,
        name: &str,
        seen: &mut FxHashSet<(&'a Path, String)>,
    ) -> Option<Export<'a>> {
        if seen.len() >= 32 || !seen.insert((file, name.to_string())) {
            return None;
        }
        let facts = self.facts.ts.get(file)?;
        if let Some(binding) = facts
            .ts
            .exported_bindings
            .iter()
            .find(|binding| binding.exported == name)
        {
            if let Some(specifier) = &binding.specifier {
                return self.import(file, specifier, &binding.local, seen);
            }
            if let Some(import) = facts
                .ts
                .imported_bindings
                .iter()
                .find(|import| !import.is_type_only && import.local == binding.local)
            {
                return self.import(file, &import.specifier, &import.imported, seen);
            }
            return Some(Export::Local(file, facts, &binding.local));
        }
        if name == "default" || facts.ts.star_reexport_specifiers.len() != 1 {
            return None;
        }
        self.import(file, &facts.ts.star_reexport_specifiers[0], name, seen)
    }
}

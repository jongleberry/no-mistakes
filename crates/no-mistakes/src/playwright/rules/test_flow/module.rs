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
    OtherRunner,
    Local(&'a Path, &'a CheckFileFacts, &'a str),
}

impl Export<'_> {
    fn same_binding(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Test, Self::Test)
            | (Self::Expect, Self::Expect)
            | (Self::OtherRunner, Self::OtherRunner) => true,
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

fn is_other_runner(specifier: &str) -> bool {
    matches!(
        specifier,
        "vitest" | "@jest/globals" | "node:test" | "bun:test"
    )
}

type Resolution<'a> = Result<Option<Export<'a>>, &'static str>;

impl<'a> Modules<'a> {
    pub fn registrar(&self, importer: &'a Path, import: &ImportRef) -> Result<bool, &'static str> {
        let mut search = ExportSearch::default();
        let mut next = self.import(importer, &import.specifier, &import.name, &mut search)?;
        while let Some(export) = next {
            match export {
                Export::Test => return Ok(true),
                Export::Expect | Export::OtherRunner => return Ok(false),
                Export::Local(file, facts, name) => {
                    let initializer = facts
                        .fixture_initializers
                        .as_ref()
                        .and_then(|fixtures| fixtures.values.get(name))
                        .ok_or(
                            "the local registrar export has no resolvable fixture initializer",
                        )?;
                    if !initializer.wrappers.is_empty() {
                        return Err(
                            "the registrar fixture initializer uses an unsupported wrapper",
                        );
                    }
                    next = self.import(
                        file,
                        &initializer.import.specifier,
                        &initializer.import.name,
                        &mut search,
                    )?;
                }
            }
        }
        Err("the registrar export could not be found")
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
        if is_other_runner(specifier) {
            return Ok(Some(Export::OtherRunner));
        }
        let Some(ImportTarget::File(file)) = self.graph.import_target(importer, specifier) else {
            return Err("the imported module could not be resolved");
        };
        if search.active.len() >= 32 || search.visits >= 128 {
            return Err("module resolution exceeded the export search limit");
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
        let facts = self
            .facts
            .ts
            .get(file)
            .ok_or("the imported module has no prepared analysis facts")?;
        if let Some(binding) = facts
            .ts
            .exported_bindings
            .iter()
            .find(|binding| binding.exported == name)
        {
            if let Some(specifier) = &binding.specifier {
                return self.import(file, specifier, &binding.local, search);
            }
            let other_runner_alias = facts.ts.callable_aliases.iter().find(|alias| {
                alias.binding_scope == 0
                    && alias.invalidated_at.is_none()
                    && alias.local == binding.local
            });
            if let Some(import) = facts.ts.imported_bindings.iter().find(|import| {
                !import.is_type_only
                    && (import.local == binding.local
                        || (is_other_runner(&import.specifier)
                            && other_runner_alias
                                .is_some_and(|alias| alias.target == import.local)))
            }) {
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
                    return Err("the export is ambiguous across star re-exports");
                }
            } else {
                binding = Some(next);
            }
        }
        Ok(binding)
    }
}

use no_mistakes_core::codebase::analysis_session::AnalysisSession;
use no_mistakes_core::codebase::check_facts::{CheckFactMap, CheckFileFacts, PlaywrightFactPlan};
use no_mistakes_core::codebase::dependencies::extract::ImportKind;
use no_mistakes_core::codebase::dependencies::graph::DepGraph;
use no_mistakes_core::fx::FxHashSet;
use no_mistakes_playwright::schema::ImportRef;
use no_mistakes_playwright::test_flow::Class;
use std::path::Path;

mod local;
mod registrar;

pub(super) struct Modules<'a> {
    pub facts: &'a CheckFactMap,
    graph: &'a DepGraph,
    session: &'a AnalysisSession,
    pub plan: &'a PlaywrightFactPlan,
    dynamic: local::DynamicExports<'a>,
    registrars: registrar::RegistrarProofs<'a>,
}

enum Export<'a> {
    Test,
    Expect,
    OtherRunner,
    Local(&'a Path, &'a CheckFileFacts, &'a str),
}

enum ImportedExport<'a> {
    Runner(Option<Export<'a>>),
    File(&'a Path),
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
    wide: bool,
}

fn is_other_runner(specifier: &str) -> bool {
    ["vitest", "@jest/globals", "node:test", "bun:test"].contains(&specifier)
}

type Resolution<'a> = Result<Option<Export<'a>>, &'static str>;

impl<'a> Modules<'a> {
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
        match self.imported_export(importer, specifier, name)? {
            ImportedExport::Runner(export) => Ok(export),
            ImportedExport::File(file) => self.search_file(file, name, search),
        }
    }

    fn imported_export(
        &self,
        importer: &Path,
        specifier: &str,
        name: &str,
    ) -> Result<ImportedExport<'a>, &'static str> {
        if name == "expect" && self.configured(importer, specifier) {
            return Ok(ImportedExport::Runner(Some(Export::Expect)));
        }
        if specifier == "@playwright/test" {
            return Ok(ImportedExport::Runner(match name {
                "test" => Some(Export::Test),
                "expect" => Some(Export::Expect),
                _ => None,
            }));
        }
        if is_other_runner(specifier) {
            return Ok(ImportedExport::Runner(Some(Export::OtherRunner)));
        }
        // The rule models test execution, so bare workspace specifiers resolve
        // to the runner's runtime entry rather than the TypeScript projection.
        self.graph
            .resolved_runtime_import_file_for_kind(importer, specifier, ImportKind::Static)
            .map(ImportedExport::File)
            .ok_or("the imported module could not be resolved")
    }

    fn search_file(
        &self,
        file: &'a Path,
        name: &str,
        search: &mut ExportSearch<'a>,
    ) -> Resolution<'a> {
        if search.active.len() >= 32 || search.visits >= if search.wide { 1024 } else { 128 } {
            return Err("module resolution exceeded the export search limit");
        }
        let key = (file, name.to_string());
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

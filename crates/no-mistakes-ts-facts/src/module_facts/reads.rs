use crate::extract::ImportKind;
use oxc_ast::ast::{ImportDeclarationSpecifier, Program, Statement};

use super::{ImportEquals, ModuleImport, ModuleLoad, TypeScriptModuleFacts};

/// A load of a whole module, with the export names read from it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ModuleRead {
    pub specifier: String,
    pub kind: ImportKind,
    /// `None` when any export may be read.
    pub names: Option<Vec<String>>,
    /// Local name of an `import * as local` or `import local = require()` binding.
    pub namespace: Option<String>,
    /// A test mock uses the load only to name or type the module. Importer
    /// lists leave it out; symbol dependents and test plans keep it.
    pub mocked: bool,
    /// Signature impact can omit an unused ESM namespace. Importer queries
    /// and test plans still account for the module load.
    pub unused_namespace: bool,
    /// A narrower selector proved for signature impact alone. An empty
    /// list identifies a mock that only names its target.
    pub signature_names: Option<Vec<String>>,
}

/// The module reads of a file whose full module facts nobody needs.
pub fn module_reads(
    program: &Program<'_>,
    semantic: Option<&oxc_semantic::SemanticBuilderReturn<'_>>,
) -> Vec<ModuleRead> {
    if !may_load_module(program) {
        return Vec::new();
    }
    let facts = match semantic {
        Some(built) => super::extract_from_semantic(&built.semantic, &built.diagnostics, false),
        None => super::extract_with_arguments(program, false),
    };
    facts.module_reads()
}

/// Skips the semantic pass for a file that cannot load a whole module. It errs
/// towards the pass: a match in a comment or a string counts too.
pub fn may_load_module(program: &Program<'_>) -> bool {
    let source = program.source_text;
    let namespace = |statement: &Statement<'_>| {
        let Statement::ImportDeclaration(import) = statement else {
            return false;
        };
        let mut specifiers = import.specifiers.iter().flatten();
        specifiers.any(|s| matches!(s, ImportDeclarationSpecifier::ImportNamespaceSpecifier(_)))
    };
    // `require` and `createRequire`; an identifier can hide either in an escape.
    source.contains("equire")
        || source.contains("importActual")
        || source.contains("\\u")
        || source.split("import").skip(1).any(|rest| {
            // `import(` with any space or comment between, or `import.defer(`.
            let rest = rest.trim_start_matches(|c: char| c.is_whitespace() || c == '\u{feff}');
            rest.starts_with(['(', '/', '.'])
        })
        || program.body.iter().any(namespace)
}

impl TypeScriptModuleFacts {
    /// Loads that name no export in the import itself: `import()`,
    /// `require()`, `import * as`, `import x = require()` and `import("x")`
    /// types. Named imports and re-exports are import bindings and exports
    /// instead. An `import "x"` declaration reads no export and has no entry.
    pub fn module_reads(&self) -> Vec<ModuleRead> {
        let loads = self.loads.iter().chain(&self.created_requires);
        loads
            .map(|load| self.load_read(load))
            .chain(
                self.imports
                    .iter()
                    .flat_map(|import| import_reads(import, self)),
            )
            .chain(self.import_equals.iter().map(import_equals_read))
            .collect()
    }

    fn load_read(&self, load: &ModuleLoad) -> ModuleRead {
        let start = load.span.start;
        let dynamic = load.kind == "dynamicImport";
        let names = if self.discarded_loads.contains(&start) {
            Some(Vec::new())
        } else if dynamic {
            self.dynamic_names(start)
        } else {
            self.require_selectors
                .get(&start)
                .map(|(names, _)| names.clone())
        };
        ModuleRead {
            specifier: load.specifier.clone(),
            kind: if dynamic {
                ImportKind::Dynamic
            } else {
                ImportKind::Require
            },
            names,
            namespace: None,
            unused_namespace: false,
            mocked: self.mocked_loads.contains(&start),
            signature_names: (dynamic
                && self
                    .mock_import_spans
                    .iter()
                    .any(|span| span.start == start))
            .then(Vec::new),
        }
    }

    fn dynamic_names(&self, start: u32) -> Option<Vec<String>> {
        if let Some(default_only) = self.wrapped_dynamic_imports.get(&start) {
            return default_only.then(|| vec!["default".into()]);
        }
        let mut selectors = self.dynamic_import_selectors.iter();
        let (_, names, _) = selectors.find(|(offset, _, _)| *offset == start)?;
        let mut names = names.clone();
        if let Some(unread) = self.unread_dynamic_names.get(&start) {
            names.retain(|name| !unread.contains(name));
        }
        Some(names)
    }
}

fn import_reads(import: &ModuleImport, facts: &TypeScriptModuleFacts) -> Vec<ModuleRead> {
    let read = |type_only, names, namespace, unused_namespace| ModuleRead {
        specifier: import.specifier.clone(),
        kind: if type_only {
            ImportKind::Type
        } else {
            ImportKind::Static
        },
        names,
        namespace,
        mocked: facts.mocked_types.contains(&import.span.start),
        unused_namespace,
        signature_names: None,
    };
    if import.is_type_reference {
        let qualifier = import.qualifier.as_ref().map(|name| vec![name.clone()]);
        let names = qualifier.or_else(|| import.picked.clone());
        return vec![read(import.type_only, names, None, false)];
    }
    let namespaces = import.bindings.iter().filter(|b| b.kind == "namespace");
    namespaces
        .flat_map(|binding| {
            let names = binding.namespace_members.clone();
            let unused = facts
                .bindings
                .get(binding.binding_id)
                .is_some_and(|local| local.id == binding.binding_id && local.references.is_empty());
            let local = || Some(binding.local.clone());
            let types = &binding.namespace_type_members;
            let type_read = (names.is_some() && !types.is_empty())
                .then(|| read(true, Some(types.clone()), local(), false));
            let ordinary = names
                .as_ref()
                .is_none_or(|values| !values.is_empty())
                .then(|| {
                    let mut entry = read(binding.type_only, names, local(), unused);
                    entry.signature_names = facts.spy_members.get(&binding.binding_id).cloned();
                    entry
                });
            ordinary.into_iter().chain(type_read)
        })
        .collect()
}

/// The binding is not followed, so it may read any export.
fn import_equals_read(import: &ImportEquals) -> ModuleRead {
    ModuleRead {
        specifier: import.specifier.clone(),
        kind: if import.type_only {
            ImportKind::Type
        } else {
            ImportKind::Require
        },
        names: None,
        namespace: Some(import.local.clone()),
        mocked: false,
        signature_names: None,
        unused_namespace: false,
    }
}

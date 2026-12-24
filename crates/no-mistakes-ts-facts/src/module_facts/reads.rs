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
fn may_load_module(program: &Program<'_>) -> bool {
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
    /// `require()`, `import * as`, `import x = require()`, `import("x")` types
    /// and side-effect imports. Named imports and re-exports are import bindings
    /// and exports instead.
    pub fn module_reads(&self) -> Vec<ModuleRead> {
        let loads = self.loads.iter().chain(&self.created_requires);
        loads
            .map(|load| self.load_read(load))
            .chain(self.imports.iter().flat_map(|import| {
                import_reads(import, self.mocked_types.contains(&import.span.start))
            }))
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
            mocked: self.mocked_loads.contains(&start),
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

/// `mocked` marks a type that only types a mocked module.
fn import_reads(import: &ModuleImport, mocked: bool) -> Vec<ModuleRead> {
    let read = |type_only, names, namespace| ModuleRead {
        specifier: import.specifier.clone(),
        kind: if type_only {
            ImportKind::Type
        } else {
            ImportKind::Static
        },
        names,
        namespace,
        mocked,
    };
    if import.bindings.is_empty() {
        let names = match (&import.qualifier, &import.picked) {
            (Some(name), _) => Some(vec![name.clone()]),
            (None, Some(names)) => Some(names.clone()),
            // An `import "x"` declaration evaluates the module and reads nothing.
            (None, None) => (!import.type_only).then(Vec::new),
        };
        return vec![read(import.type_only, names, None)];
    }
    let namespaces = import.bindings.iter().filter(|b| b.kind == "namespace");
    namespaces
        .map(|binding| {
            let names = binding.namespace_members.clone();
            read(binding.type_only, names, Some(binding.local.clone()))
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
    }
}

use crate::extract::ImportKind;

use super::{ImportEquals, ModuleImport, ModuleLoad, TypeScriptModuleFacts};

/// A load of a whole module, with the export names read from it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ModuleRead<'a> {
    pub specifier: &'a str,
    pub kind: ImportKind,
    /// `None` when any export may be read.
    pub names: Option<Vec<&'a str>>,
    /// Local name of an `import * as local` or `import local = require()` binding.
    pub namespace: Option<&'a str>,
}

impl TypeScriptModuleFacts {
    /// Loads that name no export in the import itself: `import()`,
    /// `require()`, `import * as`, `import x = require()`, `import("x")` types
    /// and side-effect imports. Named imports and re-exports are import bindings
    /// and exports instead.
    pub fn module_reads(&self) -> Vec<ModuleRead<'_>> {
        let loads = self.loads.iter().chain(&self.created_requires);
        loads
            .map(|load| self.load_read(load))
            .chain(self.imports.iter().flat_map(import_reads))
            .chain(self.import_equals.iter().map(import_equals_read))
            .collect()
    }

    fn load_read<'a>(&'a self, load: &'a ModuleLoad) -> ModuleRead<'a> {
        let start = load.span.start;
        let dynamic = load.kind == "dynamicImport";
        let names = if self.discarded_loads.contains(&start) {
            Some(Vec::new())
        } else if dynamic {
            self.dynamic_names(start)
        } else {
            self.require_selectors
                .get(&start)
                .map(|(names, _)| strings(names))
        };
        ModuleRead {
            specifier: &load.specifier,
            kind: if dynamic {
                ImportKind::Dynamic
            } else {
                ImportKind::Require
            },
            names,
            namespace: None,
        }
    }

    fn dynamic_names(&self, start: u32) -> Option<Vec<&str>> {
        if let Some(default_only) = self.wrapped_dynamic_imports.get(&start) {
            return default_only.then(|| vec!["default"]);
        }
        let mut selectors = self.dynamic_import_selectors.iter();
        let (_, names, _) = selectors.find(|(offset, _, _)| *offset == start)?;
        let mut names = strings(names);
        if let Some(unread) = self.unread_dynamic_names.get(&start) {
            names.retain(|name| !unread.iter().any(|unread| unread == name));
        }
        Some(names)
    }
}

fn import_reads(import: &ModuleImport) -> Vec<ModuleRead<'_>> {
    let read = |type_only, names, namespace| ModuleRead {
        specifier: &import.specifier,
        kind: if type_only {
            ImportKind::Type
        } else {
            ImportKind::Static
        },
        names,
        namespace,
    };
    if import.bindings.is_empty() {
        let names = match (&import.qualifier, &import.picked) {
            (Some(name), _) => Some(vec![name.as_str()]),
            (None, Some(names)) => Some(strings(names)),
            // An `import "x"` declaration evaluates the module and reads nothing.
            (None, None) => (!import.type_only).then(Vec::new),
        };
        return vec![read(import.type_only, names, None)];
    }
    let namespaces = import.bindings.iter().filter(|b| b.kind == "namespace");
    namespaces
        .map(|binding| {
            let names = binding.namespace_members.as_deref().map(strings);
            read(binding.type_only, names, Some(&binding.local))
        })
        .collect()
}

/// The binding is not followed, so it may read any export.
fn import_equals_read(import: &ImportEquals) -> ModuleRead<'_> {
    ModuleRead {
        specifier: &import.specifier,
        kind: if import.type_only {
            ImportKind::Type
        } else {
            ImportKind::Require
        },
        names: None,
        namespace: Some(&import.local),
    }
}

fn strings(names: &[String]) -> Vec<&str> {
    names.iter().map(String::as_str).collect()
}

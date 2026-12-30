use crate::import_shape::is_runtime_import;
use oxc_ast::ast::{ImportDeclarationSpecifier, Program};
use std::collections::HashSet;

mod dynamic;
mod wrappers;

pub fn extract_mdx_source(source: &str) -> StorybookFileFacts {
    crate::codebase::storybook_mdx::extract_mdx_source(source)
}
pub(crate) use dynamic::DynamicStoryImports;
pub use wrappers::{ArgumentCall, Shape, WrappedExport, WrapperFacts};

#[derive(Debug, Clone, Default)]
#[doc(hidden)]
pub struct StorybookFileFacts {
    pub used_runtime_imports: Vec<UsedRuntimeImport>,
    pub side_effect_imports: Vec<StorybookSideEffectImport>,
    pub wrappers: WrapperFacts,
}

#[derive(Debug, Clone, PartialEq, Eq)]
#[doc(hidden)]
pub struct UsedRuntimeImport {
    pub source: String,
    pub imported: String,
    pub local: String,
    pub namespace: bool,
    pub line: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
#[doc(hidden)]
pub struct StorybookSideEffectImport {
    pub source: String,
    pub line: u32,
}

pub(crate) fn extract_program_with_references(
    source: &str,
    program: &Program<'_>,
    referenced: &HashSet<&str>,
) -> StorybookFileFacts {
    let mut used_runtime_imports = Vec::new();
    let mut side_effect_imports = Vec::new();
    for stmt in &program.body {
        let oxc_ast::ast::Statement::ImportDeclaration(import) = stmt else {
            continue;
        };
        if !is_runtime_import(import) {
            continue;
        }
        let Some(specifiers) = &import.specifiers else {
            side_effect_imports.push(StorybookSideEffectImport {
                source: crate::ast::js_literal(&import.source).into_owned(),
                line: crate::codebase::ts_source::byte_offset_to_line(
                    source,
                    import.span.start as usize,
                ),
            });
            continue;
        };
        for specifier in specifiers {
            let Some(imported) = imported_name(specifier) else {
                continue;
            };
            let local = local_name(specifier);
            if !referenced.contains(local) {
                continue;
            }
            used_runtime_imports.push(UsedRuntimeImport {
                source: crate::ast::js_literal(&import.source).into_owned(),
                imported,
                local: local.to_string(),
                namespace: matches!(
                    specifier,
                    ImportDeclarationSpecifier::ImportNamespaceSpecifier(_)
                ),
                line: crate::codebase::ts_source::byte_offset_to_line(
                    source,
                    import.span.start as usize,
                ),
            });
        }
    }
    StorybookFileFacts {
        used_runtime_imports,
        side_effect_imports,
        wrappers: wrappers::extract(program),
    }
}

fn imported_name(specifier: &ImportDeclarationSpecifier<'_>) -> Option<String> {
    match specifier {
        ImportDeclarationSpecifier::ImportDefaultSpecifier(_) => Some("default".to_string()),
        ImportDeclarationSpecifier::ImportNamespaceSpecifier(_) => Some("*".to_string()),
        ImportDeclarationSpecifier::ImportSpecifier(specifier)
            if !specifier.import_kind.is_type() =>
        {
            Some(crate::ast::module_export_name(&specifier.imported).into_owned())
        }
        ImportDeclarationSpecifier::ImportSpecifier(_) => None,
    }
}

fn local_name<'a>(specifier: &'a ImportDeclarationSpecifier<'a>) -> &'a str {
    match specifier {
        ImportDeclarationSpecifier::ImportDefaultSpecifier(specifier) => {
            specifier.local.name.as_ref()
        }
        ImportDeclarationSpecifier::ImportNamespaceSpecifier(specifier) => {
            specifier.local.name.as_ref()
        }
        ImportDeclarationSpecifier::ImportSpecifier(specifier) => specifier.local.name.as_ref(),
    }
}

#[cfg(test)]
mod tests;

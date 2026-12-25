use oxc_ast::ast::{
    ArrayExpressionElement, BindingPattern, Declaration, ExportDefaultDeclarationKind, Expression,
    ObjectPropertyKind, Program, Statement,
};

/// Proves that evaluating the module body does no observable work of its own.
/// Static dependencies are handled separately through the resolved graph.
pub(super) fn is_inert(program: &Program<'_>) -> bool {
    program.body.iter().all(|statement| match statement {
        Statement::EmptyStatement(_)
        | Statement::ExportAllDeclaration(_)
        | Statement::ExportFromDeclaration(_)
        | Statement::ExportNamedDeclaration(_) => true,
        Statement::ImportDeclaration(import) => {
            import.import_kind.is_type()
                || import
                    .specifiers
                    .as_ref()
                    .is_some_and(|specifiers| !specifiers.is_empty())
        }
        Statement::ExportDeclaration(export) => inert_declaration(&export.declaration),
        Statement::ExportDefaultDeclaration(export) => {
            matches!(
                export.declaration,
                ExportDefaultDeclarationKind::FunctionDeclaration(_)
                    | ExportDefaultDeclarationKind::TSInterfaceDeclaration(_)
            ) || export
                .declaration
                .as_expression()
                .is_some_and(inert_initializer)
        }
        other => other.as_declaration().is_some_and(inert_declaration),
    })
}

pub(super) fn has_type_only_export(program: &Program<'_>) -> bool {
    program.body.iter().any(|statement| match statement {
        Statement::ExportAllDeclaration(export) => export.export_kind.is_type(),
        Statement::ExportNamedDeclaration(export) => {
            export.export_kind.is_type()
                || export
                    .specifiers
                    .iter()
                    .any(|specifier| specifier.export_kind.is_type())
        }
        Statement::ExportFromDeclaration(export) => {
            export.export_kind.is_type()
                || export
                    .specifiers
                    .iter()
                    .any(|specifier| specifier.export_kind.is_type())
        }
        _ => false,
    })
}

fn inert_declaration(declaration: &Declaration<'_>) -> bool {
    match declaration {
        Declaration::FunctionDeclaration(_)
        | Declaration::TSTypeAliasDeclaration(_)
        | Declaration::TSInterfaceDeclaration(_) => true,
        Declaration::VariableDeclaration(declaration) => {
            !declaration.kind.is_using()
                && declaration.declarations.iter().all(|binding| {
                    matches!(binding.id, BindingPattern::BindingIdentifier(_))
                        && binding.init.as_ref().is_none_or(inert_initializer)
                })
        }
        _ => false,
    }
}

fn inert_initializer(expression: &Expression<'_>) -> bool {
    match expression.get_inner_expression() {
        Expression::ArrayExpression(array) => array.elements.iter().all(|element| {
            matches!(element, ArrayExpressionElement::Elision(_))
                || element.as_expression().is_some_and(inert_initializer)
        }),
        Expression::ObjectExpression(object) => object.properties.iter().all(|property| {
            matches!(property, ObjectPropertyKind::ObjectProperty(property)
                if !property.key.is_computed() && inert_initializer(&property.value))
        }),
        Expression::ArrowFunctionExpression(_) | Expression::FunctionExpression(_) => true,
        expression => expression.is_literal(),
    }
}

impl super::TsFileFacts {
    /// The previous revision is a distinct input to the request's parser.
    pub(crate) fn inert_revision(&self, path: &std::path::Path, source: &str) -> bool {
        use crate::codebase::dependencies::extract::{
            extract_import_facts_from_program_with_source_and_demands, ExtractedImport, ImportKind,
        };

        // Reuse the current import facts. A changed load order can also change
        // observable initialization, even if every specifier still exists.
        crate::ast::with_program(path, source, |program, _| {
            if !is_inert(program) {
                return false;
            }
            let previous = extract_import_facts_from_program_with_source_and_demands(
                program, source, false, false, false,
            );
            if program.source_type.is_typescript() {
                let Some(current) = self.module_bindings.as_deref() else {
                    return false;
                };
                let prior = crate::codebase::ts_source::module_facts::extract_with_arguments(
                    program, false,
                );
                // Transforms differ on empty sourced exports. A retained
                // empty export must not mask a lost load in the erased case.
                if loads_after_elision(&prior) != loads_after_elision(current) {
                    return false;
                }
            }
            let runtime = |import: &&ExtractedImport| import.kind == ImportKind::Static;
            previous
                .imports
                .iter()
                .filter(runtime)
                .map(|i| &i.specifier)
                .eq(self.imports.iter().filter(runtime).map(|i| &i.specifier))
        })
        .unwrap_or(false)
    }
}

/// A surviving binding can move across a re-export even when its specifier
/// stays the same. Preserve the first evaluation of each dependency in source
/// order. The separate static comparison above covers verbatim module syntax.
fn loads_after_elision(
    module: &crate::codebase::ts_source::module_facts::TypeScriptModuleFacts,
) -> (Vec<&str>, Vec<&str>) {
    let used: crate::fx::FxHashSet<_> = module
        .bindings
        .iter()
        .filter(|binding| binding.imported && binding.references.iter().any(|r| r.runtime))
        .map(|binding| binding.id)
        .collect();
    let imports = module
        .imports
        .iter()
        .filter(|import| {
            !import.type_only
                && (import.bindings.is_empty()
                    || import
                        .bindings
                        .iter()
                        .any(|binding| !binding.type_only && used.contains(&binding.binding_id)))
        })
        .map(|import| (import.span.start, import.specifier.as_str(), false));
    let reexports = module
        .exports
        .iter()
        .filter(|export| !export.type_only)
        .filter_map(|export| {
            let empty = export.local.is_empty() && export.exported.is_empty();
            Some((export.span.start, export.specifier.as_deref()?, empty))
        });
    let mut loads: Vec<_> = imports.chain(reexports).collect();
    loads.sort_unstable_by_key(|&(start, _, _)| start);
    let order = |keep_empty: bool| {
        let mut seen = crate::fx::FxHashSet::default();
        loads
            .iter()
            .filter_map(|&(_, specifier, empty)| {
                ((keep_empty || !empty) && seen.insert(specifier)).then_some(specifier)
            })
            .collect()
    };
    (order(false), order(true))
}

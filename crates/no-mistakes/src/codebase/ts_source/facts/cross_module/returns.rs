use super::jsx::Shape;
mod fixed;
use crate::codebase::ts_symbols::{ExportKind, FileSymbols};
use crate::fx::{fx_map, FxHashMap, FxHashSet};
use oxc_ast::ast::{
    ArrowFunctionBody, Declaration, ExportDefaultDeclarationKind, Expression, Function,
    FunctionBody, Program, Statement,
};
use oxc_semantic::{SemanticBuilder, SemanticBuilderReturn};

// Only inspect top-level declarations published as values. Do not walk function
// bodies. One direct local call can supply keys without following imports.
pub(super) fn collect<'a>(
    program: &'a Program<'a>,
    symbols: &FileSymbols,
    semantic: Option<&SemanticBuilderReturn<'a>>,
) -> FxHashMap<String, Shape> {
    let mut shapes = fx_map();
    let exported: FxHashSet<&str> = symbols
        .exports
        .iter()
        .filter(|export| {
            !export.is_type_only && !matches!(export.kind, ExportKind::ReExport { .. })
        })
        .map(|export| export.local.as_deref().unwrap_or(&export.name))
        .collect();
    if exported.is_empty() {
        return shapes;
    }
    let owned = std::cell::OnceCell::new();
    let scopes = || {
        &semantic
            .unwrap_or_else(|| {
                owned.get_or_init(|| SemanticBuilder::new().with_build_nodes(true).build(program))
            })
            .semantic
    };
    let mut record = |name: &str, result: &Expression<'_>| {
        if !matches!(
            result.get_inner_expression(),
            Expression::ObjectExpression(_)
                | Expression::ConditionalExpression(_)
                | Expression::CallExpression(_)
        ) {
            return;
        }
        if exported.contains(name) {
            if let Some(shape) = fixed::shape(result, &scopes) {
                shapes.insert(name.to_owned(), shape);
            }
        }
    };
    for statement in &program.body {
        let declaration = match statement {
            Statement::ExportDeclaration(export) => Some(&export.declaration),
            Statement::ExportDefaultDeclaration(export) => {
                match &export.declaration {
                    ExportDefaultDeclarationKind::FunctionDeclaration(f) => {
                        if let Some(result) = function(f) {
                            record(
                                f.id.as_ref().map_or("default", |id| id.name.as_str()),
                                result,
                            );
                        }
                    }
                    other => {
                        if let Some(result) = other.as_expression().and_then(initializer) {
                            record("default", result);
                        }
                    }
                }
                continue;
            }
            other => other.as_declaration(),
        };
        match declaration {
            Some(Declaration::FunctionDeclaration(f)) => {
                if let (Some(id), Some(result)) = (&f.id, function(f)) {
                    record(id.name.as_str(), result);
                }
            }
            Some(Declaration::VariableDeclaration(decl)) if decl.kind.is_const() => {
                for var in &decl.declarations {
                    if let (Some(id), Some(result)) = (
                        var.id.get_binding_identifier(),
                        var.init.as_ref().and_then(initializer),
                    ) {
                        record(id.name.as_str(), result);
                    }
                }
            }
            _ => {}
        }
    }
    if shapes.keys().any(|key| key != "default") {
        let scopes = scopes().scoping();
        let roots = scopes.get_bindings(scopes.root_scope_id());
        shapes.retain(|key, _| {
            key == "default"
                || roots.get(key.as_str()).is_some_and(|&symbol| {
                    !scopes.symbol_is_mutated(symbol)
                        && scopes.symbol_redeclarations(symbol).is_empty()
                })
        });
    }
    shapes
}

fn function<'a, 'b>(f: &'b Function<'a>) -> Option<&'b Expression<'a>> {
    if f.r#async || f.generator {
        return None;
    }
    returned(f.body.as_ref()?)
}

fn initializer<'a, 'b>(expr: &'b Expression<'a>) -> Option<&'b Expression<'a>> {
    match expr.get_inner_expression() {
        Expression::FunctionExpression(f) => function(f),
        Expression::ArrowFunctionExpression(arrow) if !arrow.r#async => match &arrow.body {
            ArrowFunctionBody::FunctionBody(body) => returned(body),
            _ => arrow.get_expression(),
        },
        _ => None,
    }
}

fn returned<'a, 'b>(body: &'b FunctionBody<'a>) -> Option<&'b Expression<'a>> {
    let (Statement::ReturnStatement(ret), setup) = body.statements.split_last()? else {
        return None;
    };
    setup
        .iter()
        .all(|s| {
            matches!(s, Statement::FunctionDeclaration(_))
                || matches!(s, Statement::VariableDeclaration(d) if d.kind.is_const())
        })
        .then_some(ret.argument.as_ref()?)
}

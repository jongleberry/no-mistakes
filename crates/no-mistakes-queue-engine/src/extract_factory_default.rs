use crate::extract_helpers::binding_name;
use crate::extract_model::FileData;
use crate::extract_visitor::QueueVisitor;
use oxc_ast::ast::{
    Declaration, ExportDefaultDeclaration, ExportDefaultDeclarationKind, Expression,
};

pub(crate) fn note_export_default<'a>(
    visitor: &mut QueueVisitor<'a>,
    decl: &ExportDefaultDeclaration<'a>,
) {
    match &decl.declaration {
        ExportDefaultDeclarationKind::FunctionDeclaration(func) => {
            visitor.facts.has_default_function = true;
            visitor.facts.default_function_name = func.id.as_ref().map(|id| id.name.to_string());
            visitor.facts.tracked_default_job =
                func.body.is_some() && default_input(visitor, &func.params);
            crate::job_options::note_factory_default_function(visitor, func);
            visitor.facts.exported_values.insert("default".to_string());
        }
        ExportDefaultDeclarationKind::ClassDeclaration(_) => {
            visitor.facts.exported_values.insert("default".to_string());
        }
        ExportDefaultDeclarationKind::TSInterfaceDeclaration(_) => {}
        kind => {
            if let Some(expr) = kind.as_expression() {
                if let Expression::Identifier(id) = expr.get_inner_expression() {
                    visitor.facts.default_export_alias = Some(id.name.to_string());
                } else {
                    let expr = expr.get_inner_expression();
                    if let Some(params) = callable_params(expr) {
                        crate::job_options::note_factory_variable(visitor, "default", expr);
                        visitor.facts.has_default_function = true;
                        visitor.facts.tracked_default_job = default_input(visitor, params);
                    }
                    visitor.export_publish_result("default", expr, false);
                    visitor.note_default_queue(expr);
                    visitor.facts.exported_values.insert("default".to_string());
                }
            }
        }
    }
}

// A default export is visited before its body. Identify the exact parameter
// list so unrelated helper functions cannot supply processor bindings.
fn default_input(
    visitor: &mut QueueVisitor<'_>,
    params: &oxc_ast::ast::FormalParameters<'_>,
) -> bool {
    if let Some(oxc_ast::ast::BindingPattern::ObjectPattern(object)) =
        params.items.first().map(|arg| &arg.pattern)
    {
        if object.properties.iter().any(|prop| {
            !prop.key.is_computed()
                && no_mistakes_ts_facts::ast::property_key_name(&prop.key).as_deref()
                    == Some("name")
        }) {
            visitor.workers.work.default_pattern = Some(params.span.start);
            return true;
        }
    }
    tracked_input(params)
}

fn tracked_input(params: &oxc_ast::ast::FormalParameters<'_>) -> bool {
    params
        .items
        .first()
        .is_some_and(|param| binding_name(&param.pattern).as_deref() == Some("job"))
}

fn callable_params<'a>(expr: &'a Expression<'a>) -> Option<&'a oxc_ast::ast::FormalParameters<'a>> {
    match expr {
        Expression::ArrowFunctionExpression(arrow) => Some(&arrow.params),
        Expression::FunctionExpression(function) => Some(&function.params),
        _ => None,
    }
}

// Only module declarations can supply a local default. Resolve after the walk
// so an export list can precede the binding and export-from stays separate.
pub(crate) fn resolve_default_function(facts: &mut FileData, program: &oxc_ast::ast::Program<'_>) {
    use oxc_ast::ast::{Statement, VariableDeclarationKind};
    let Some(local) = facts.default_export_alias.as_ref().or_else(|| {
        facts
            .reexports
            .iter()
            .find(|(name, _)| name == "default" && !facts.export_from.contains_key(name))
            .map(|(_, local)| local)
    }) else {
        return;
    };
    let params = program.body.iter().find_map(|stmt| {
        let declaration = match stmt {
            Statement::ExportDeclaration(export) => &export.declaration,
            _ => stmt.as_declaration()?,
        };
        match declaration {
            Declaration::FunctionDeclaration(func)
                if func.body.is_some() && func.id.as_ref()?.name == local.as_str() =>
            {
                Some(func.params.as_ref())
            }
            Declaration::VariableDeclaration(vars)
                if vars.kind == VariableDeclarationKind::Const =>
            {
                let var = vars
                    .declarations
                    .iter()
                    .find(|var| binding_name(&var.id).as_ref() == Some(local))?;
                callable_params(var.init.as_ref()?.get_inner_expression())
            }
            _ => None,
        }
    });
    if let Some(params) = params {
        facts.has_default_function = true;
        facts.default_function_name = Some(local.clone());
        facts.tracked_default_job = tracked_input(params);
    }
}

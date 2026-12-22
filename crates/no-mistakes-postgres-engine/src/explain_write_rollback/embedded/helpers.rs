//! Rollback helper callback and executor binding helpers.
use super::expr::eval_expr;
use super::flow::{ActiveHelper, Analyzer, ImportTarget};
use super::state::FlowState;
use crate::fx::FxHashMap;
use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{
    ArrowFunctionBody, ArrowFunctionExpression, BindingPattern, CallExpression, Expression,
    FormalParameter, Function, ImportDeclarationSpecifier, ImportOrExportKind, Program, Statement,
};

pub(super) fn eval_helper_callback<'a>(
    analyzer: &mut Analyzer<'a>,
    expr: &Expression<'a>,
    specifier: &str,
    export: &str,
    callback_argument: usize,
) -> bool {
    let meta = Some((specifier, export, callback_argument));
    match unwrap_ts_wrappers(expr) {
        Expression::ArrowFunctionExpression(arrow) => {
            eval_arrow(analyzer, arrow, meta);
            true
        }
        Expression::FunctionExpression(func) => {
            eval_function(analyzer, func, meta);
            true
        }
        _ => false,
    }
}

pub(super) fn eval_arrow<'a>(
    analyzer: &mut Analyzer<'a>,
    arrow: &ArrowFunctionExpression<'a>,
    helper_meta: Option<(&str, &str, usize)>,
) {
    eval_callback_body(
        analyzer,
        &arrow.params.items,
        helper_meta,
        |a, h| match &arrow.body {
            ArrowFunctionBody::FunctionBody(block) => a.analyze_body(&block.statements, h),
            other => {
                if let Some(expr) = other.as_expression() {
                    a.analyze_with_helper(h, |a| eval_expr(a, expr, FlowState::default()));
                }
            }
        },
    );
}

pub(super) fn eval_function<'a>(
    analyzer: &mut Analyzer<'a>,
    func: &Function<'a>,
    helper_meta: Option<(&str, &str, usize)>,
) {
    let Some(body) = &func.body else {
        return;
    };
    eval_callback_body(analyzer, &func.params.items, helper_meta, |a, h| {
        a.analyze_body(&body.statements, h);
    });
}

fn eval_callback_body<'a>(
    analyzer: &mut Analyzer<'a>,
    params: &[FormalParameter<'a>],
    helper_meta: Option<(&str, &str, usize)>,
    run: impl FnOnce(&mut Analyzer<'a>, Option<ActiveHelper>),
) {
    analyzer.scopes.push(FxHashMap::default());
    let mut first_param_exec = None;
    for (i, param) in params.iter().enumerate() {
        if i == 0 {
            if let BindingPattern::BindingIdentifier(id) = &param.pattern {
                first_param_exec = Some(analyzer.alloc_binding(id.name.as_str()));
                continue;
            }
        }
        analyzer.bind_pattern(&param.pattern);
    }
    let helper = helper_meta.map(|(specifier, export, callback_argument)| ActiveHelper {
        specifier: specifier.to_owned(),
        export: export.to_owned(),
        callback_argument,
        callback_param_exec: first_param_exec,
        has_params: !params.is_empty(),
    });
    run(analyzer, helper);
    analyzer.scopes.pop();
}

pub(super) fn resolve_imported_callee(
    analyzer: &Analyzer<'_>,
    callee: &Expression<'_>,
) -> Option<(String, String)> {
    match unwrap_ts_wrappers(callee) {
        Expression::Identifier(id) => {
            let binding = analyzer.lookup_binding(id.name.as_str())?;
            let ImportTarget::Named { specifier, export } = analyzer.imports.get(&binding)? else {
                return None;
            };
            Some((specifier.clone(), export.clone()))
        }
        expr => {
            let member = expr.as_member_expression()?;
            let Expression::Identifier(id) = unwrap_ts_wrappers(member.object()) else {
                return None;
            };
            let binding = analyzer.lookup_binding(id.name.as_str())?;
            let ImportTarget::Namespace { specifier } = analyzer.imports.get(&binding)? else {
                return None;
            };
            let export = no_mistakes_ts_facts::ast::member_property_name(member)?.into_owned();
            Some((specifier.clone(), export))
        }
    }
}

pub(super) fn call_executor_id(analyzer: &Analyzer<'_>, call: &CallExpression<'_>) -> Option<u32> {
    let target = crate::embedded::member_query_receiver(call).unwrap_or(&call.callee);
    let Expression::Identifier(id) = unwrap_ts_wrappers(target) else {
        return None;
    };
    analyzer.lookup_binding(id.name.as_str())
}

pub(super) fn collect_imports(
    program: &Program<'_>,
) -> (FxHashMap<u32, ImportTarget>, FxHashMap<String, u32>, u32) {
    let mut imports = FxHashMap::default();
    let mut top_scope = FxHashMap::default();
    let mut next_id = 0u32;
    for stmt in &program.body {
        let Statement::ImportDeclaration(import) = stmt else {
            continue;
        };
        if import.import_kind == ImportOrExportKind::Type {
            continue;
        }
        let specifier = no_mistakes_ts_facts::ast::js_literal(&import.source).into_owned();
        for spec in import.specifiers.iter().flatten() {
            let (local, target) = match spec {
                ImportDeclarationSpecifier::ImportSpecifier(named) => {
                    if named.import_kind == ImportOrExportKind::Type {
                        continue;
                    }
                    let export =
                        no_mistakes_ts_facts::ast::module_export_name(&named.imported).into_owned();
                    (
                        named.local.name.to_string(),
                        ImportTarget::Named {
                            specifier: specifier.clone(),
                            export,
                        },
                    )
                }
                ImportDeclarationSpecifier::ImportDefaultSpecifier(default) => (
                    default.local.name.to_string(),
                    ImportTarget::Named {
                        specifier: specifier.clone(),
                        export: "default".to_owned(),
                    },
                ),
                ImportDeclarationSpecifier::ImportNamespaceSpecifier(namespace) => (
                    namespace.local.name.to_string(),
                    ImportTarget::Namespace {
                        specifier: specifier.clone(),
                    },
                ),
            };
            next_id += 1;
            imports.insert(next_id, target);
            top_scope.insert(local, next_id);
        }
    }
    (imports, top_scope, next_id)
}

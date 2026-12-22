//! Rollback helper callback and executor binding helpers.
use super::expr::eval_expr;
use super::flow::{ActiveHelper, Analyzer, FlowState, ImportTarget};
use crate::fx::FxHashMap;
use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{
    ArrowFunctionBody, BindingPattern, CallExpression, Expression, FormalParameter,
    ImportDeclarationSpecifier, ImportOrExportKind, Program, Statement,
};

pub(super) fn eval_helper_callback<'a>(
    analyzer: &mut Analyzer<'a>,
    expr: &Expression<'a>,
    specifier: &str,
    export: &str,
    callback_argument: usize,
) -> bool {
    match unwrap_ts_wrappers(expr) {
        Expression::ArrowFunctionExpression(arrow) => {
            eval_arrow(
                analyzer,
                arrow,
                Some((specifier, export, callback_argument)),
            );
            true
        }
        Expression::FunctionExpression(func) => {
            if let Some(body) = &func.body {
                eval_callback_body(
                    analyzer,
                    &func.params.items,
                    Some((specifier, export, callback_argument)),
                    |a, h| a.analyze_body(&body.statements, h),
                );
            }
            true
        }
        _ => false,
    }
}

pub(super) fn eval_arrow<'a>(
    analyzer: &mut Analyzer<'a>,
    arrow: &oxc_ast::ast::ArrowFunctionExpression<'a>,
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
                    let prev_helper = a.active_helper.take();
                    let prev_recorded = std::mem::take(&mut a.recorded_in_fn);
                    a.active_helper = h;
                    let joined = eval_expr(a, expr, FlowState::default())
                        .merge_all_exits()
                        .unwrap_or_default();
                    a.finalize_recorded(joined);
                    a.active_helper = prev_helper;
                    a.recorded_in_fn = prev_recorded;
                }
            }
        },
    );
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
        Expression::Identifier(id) => match analyzer.imports.get(id.name.as_str())? {
            ImportTarget::Named { specifier, export } => Some((specifier.clone(), export.clone())),
            ImportTarget::Namespace { .. } => None,
        },
        Expression::StaticMemberExpression(member) => {
            let Expression::Identifier(obj) = unwrap_ts_wrappers(&member.object) else {
                return None;
            };
            match analyzer.imports.get(obj.name.as_str())? {
                ImportTarget::Namespace { specifier } => {
                    Some((specifier.clone(), member.property.name.to_string()))
                }
                ImportTarget::Named { .. } => None,
            }
        }
        _ => None,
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
) -> (FxHashMap<String, ImportTarget>, FxHashMap<String, u32>, u32) {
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
                ImportDeclarationSpecifier::ImportSpecifier(named)
                    if named.import_kind != ImportOrExportKind::Type =>
                {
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
                ImportDeclarationSpecifier::ImportDefaultSpecifier(def) => (
                    def.local.name.to_string(),
                    ImportTarget::Named {
                        specifier: specifier.clone(),
                        export: "default".into(),
                    },
                ),
                ImportDeclarationSpecifier::ImportNamespaceSpecifier(ns) => (
                    ns.local.name.to_string(),
                    ImportTarget::Namespace {
                        specifier: specifier.clone(),
                    },
                ),
                _ => continue,
            };
            imports.insert(local.clone(), target);
            next_id += 1;
            top_scope.insert(local, next_id);
        }
    }
    (imports, top_scope, next_id)
}

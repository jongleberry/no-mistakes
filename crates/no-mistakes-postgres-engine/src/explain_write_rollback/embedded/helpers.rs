//! Rollback helper callback and executor binding helpers.
use super::expr::eval_expr;
use super::flow::{ActiveHelper, Analyzer};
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
    call_span: (u32, u32),
    callback_argument: usize,
) -> bool {
    let meta = Some((call_span, callback_argument));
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
    helper_meta: Option<((u32, u32), usize)>,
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
    helper_meta: Option<((u32, u32), usize)>,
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
    helper_meta: Option<((u32, u32), usize)>,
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
    let helper = helper_meta.map(|(call_span, callback_argument)| ActiveHelper {
        call_span,
        callback_argument,
        callback_param_exec: first_param_exec,
        has_params: !params.is_empty(),
    });
    run(analyzer, helper);
    analyzer.scopes.pop();
}

pub(super) fn call_executor_id(analyzer: &Analyzer<'_>, call: &CallExpression<'_>) -> Option<u32> {
    let target = crate::embedded::member_query_receiver(call).unwrap_or(&call.callee);
    let Expression::Identifier(id) = unwrap_ts_wrappers(target) else {
        return None;
    };
    analyzer.lookup_binding(id.name.as_str())
}

pub(super) fn collect_imports(program: &Program<'_>) -> (FxHashMap<String, u32>, u32) {
    let mut top_scope = FxHashMap::default();
    let mut next_id = 0u32;
    for stmt in &program.body {
        let Statement::ImportDeclaration(import) = stmt else {
            continue;
        };
        if import.import_kind == ImportOrExportKind::Type {
            continue;
        }
        for spec in import.specifiers.iter().flatten() {
            let local = match spec {
                ImportDeclarationSpecifier::ImportSpecifier(named) => {
                    if named.import_kind == ImportOrExportKind::Type {
                        continue;
                    }
                    named.local.name.to_string()
                }
                ImportDeclarationSpecifier::ImportDefaultSpecifier(default) => {
                    default.local.name.to_string()
                }
                ImportDeclarationSpecifier::ImportNamespaceSpecifier(namespace) => {
                    namespace.local.name.to_string()
                }
            };
            next_id += 1;
            top_scope.insert(local, next_id);
        }
    }
    (top_scope, next_id)
}

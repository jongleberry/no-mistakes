use super::imported_exports::{FuncBody, FuncRef};
use super::targets::Wrapper;
use super::Writes;
use oxc_ast::ast::{
    BindingPattern, Class, Expression, Function, ObjectPropertyKind, ReturnStatement,
};
use oxc_ast_visit::Visit;
use oxc_semantic::SymbolId;
use std::collections::BTreeMap;

type ParamMap = BTreeMap<SymbolId, (usize, Vec<Option<String>>)>;

#[derive(Clone, Debug)]
pub(super) struct ReturnAlias {
    pub(super) param: usize,
    pub(super) path: Vec<Option<String>>,
    pub(super) wrapper: Wrapper,
}

#[derive(Clone, Debug)]
pub(super) enum ReturnOutcome {
    Aliases(Vec<ReturnAlias>),
    Unknown,
}

pub(super) fn analyze_returns<'a>(writes: &Writes<'_, 'a>, func: FuncRef<'a>) -> ReturnOutcome {
    if func.params.rest.is_some()
        || writes.uses_unbound_arguments(func.span)
        || !writes.active_returns.borrow_mut().insert(func.span)
    {
        return ReturnOutcome::Unknown;
    }
    let outcome = analyze_returns_inner(writes, func);
    writes.active_returns.borrow_mut().remove(&func.span);
    outcome
}

fn analyze_returns_inner<'a>(writes: &Writes<'_, 'a>, func: FuncRef<'a>) -> ReturnOutcome {
    let Some(body) = func.body else {
        return ReturnOutcome::Unknown;
    };
    let mut param_map = BTreeMap::new();
    for (index, item) in func.params.items.iter().enumerate() {
        if item
            .initializer
            .as_deref()
            .is_some_and(|init| !is_primitive(init.get_inner_expression()))
        {
            continue;
        }
        map_param_pattern(&item.pattern, index, &[], &mut param_map);
    }
    let mut aliases = Vec::new();
    match body {
        FuncBody::Expr(expr) => {
            if !collect_expr(writes, expr, &param_map, &mut aliases) {
                return ReturnOutcome::Unknown;
            }
        }
        FuncBody::Block(block) => {
            let mut collector = ReturnCollector {
                writes,
                params: &param_map,
                aliases: &mut aliases,
                unknown: false,
            };
            collector.visit_function_body(block);
            if collector.unknown {
                return ReturnOutcome::Unknown;
            }
        }
    }
    ReturnOutcome::Aliases(aliases)
}

fn map_param_pattern(
    pattern: &BindingPattern<'_>,
    index: usize,
    path: &[Option<String>],
    map: &mut ParamMap,
) {
    if let BindingPattern::AssignmentPattern(assign) = pattern {
        if !is_primitive(assign.right.get_inner_expression()) {
            return;
        }
        map_param_pattern(&assign.left, index, path, map);
        return;
    }
    if let BindingPattern::ObjectPattern(obj) = pattern {
        for prop in &obj.properties {
            let mut next = path.to_vec();
            next.push(crate::ast::property_key_name(&prop.key).map(|k| k.into_owned()));
            map_param_pattern(&prop.value, index, &next, map);
        }
        if let Some(rest) = &obj.rest {
            map_param_pattern(&rest.argument, index, path, map);
        }
        return;
    }
    for id in pattern.get_binding_identifiers() {
        if let Some(sym) = id.symbol_id.get() {
            map.insert(sym, (index, path.to_vec()));
        }
    }
}

fn collect_expr(
    writes: &Writes<'_, '_>,
    expr: &Expression<'_>,
    params: &ParamMap,
    out: &mut Vec<ReturnAlias>,
) -> bool {
    let expr = expr.get_inner_expression();
    if is_primitive(expr) {
        return true;
    }
    if let Expression::ObjectExpression(obj) = expr {
        return obj.properties.iter().all(|prop| {
            let (value, wrap) = match prop {
                ObjectPropertyKind::SpreadProperty(s) => (&s.argument, Wrapper::Shallow),
                ObjectPropertyKind::ObjectProperty(p) => (
                    &p.value,
                    Wrapper::Slot(crate::ast::property_key_name(&p.key).map(|k| k.into_owned())),
                ),
                ObjectPropertyKind::MethodProperty(_) => return false,
            };
            let mut sub = Vec::new();
            collect_expr(writes, value, params, &mut sub) && {
                for mut alias in sub {
                    match &wrap {
                        Wrapper::Shallow if alias.wrapper == Wrapper::None => {
                            alias.wrapper = Wrapper::Shallow;
                        }
                        Wrapper::Slot(key) => alias.wrapper = Wrapper::Slot(key.clone()),
                        _ => {}
                    }
                    out.push(alias);
                }
                true
            }
        });
    }
    let targets = writes.roots(expr);
    !targets.is_empty()
        && targets.into_iter().all(|target| {
            let Some((param, base)) = params.get(&target.symbol) else {
                return false;
            };
            let mut path = base.clone();
            path.extend(target.path);
            out.push(ReturnAlias {
                param: *param,
                path,
                wrapper: target.wrapper,
            });
            true
        })
}

fn is_primitive(expr: &Expression<'_>) -> bool {
    matches!(
        expr,
        Expression::BooleanLiteral(_)
            | Expression::NullLiteral(_)
            | Expression::NumericLiteral(_)
            | Expression::BigIntLiteral(_)
            | Expression::StringLiteral(_)
            | Expression::TemplateLiteral(_)
            | Expression::UnaryExpression(_)
            | Expression::BinaryExpression(_)
    ) || matches!(expr, Expression::Identifier(id) if id.name == "undefined")
}

struct ReturnCollector<'r, 's, 'a> {
    writes: &'r Writes<'s, 'a>,
    params: &'r ParamMap,
    aliases: &'r mut Vec<ReturnAlias>,
    unknown: bool,
}

impl<'a> Visit<'a> for ReturnCollector<'_, '_, 'a> {
    fn visit_return_statement(&mut self, stmt: &ReturnStatement<'a>) {
        if let Some(arg) = &stmt.argument {
            if !self.unknown && !collect_expr(self.writes, arg, self.params, self.aliases) {
                self.unknown = true;
            }
        }
    }
    fn visit_function(&mut self, _: &Function<'a>, _: oxc_semantic::ScopeFlags) {}
    fn visit_arrow_function_expression(&mut self, _: &oxc_ast::ast::ArrowFunctionExpression<'a>) {}
    fn visit_class(&mut self, _: &Class<'a>) {}
}

//! JSX traversal for row guards, child component uses, and list iteration.

mod props;

use super::super::facts::{
    ActionCall, ChildUse, FilePendingFacts, GuardKind, PropVal, RowGuard, RowKey, SetterEscape,
    UnitFacts, ValueSource,
};
use super::expr::{
    collect_bare_global_locks, is_global_lock_expr, resolve_source, symbol_of, unwrap_expr,
};
use super::state::UnitScope;
use no_mistakes_core::fx::FxHashMap;
use oxc_ast::ast::{
    BindingPattern, Expression, JSXAttributeItem, JSXAttributeValue, JSXElementName,
    JSXOpeningElement, Statement, VariableDeclarator,
};
use oxc_ast_visit::Visit;
use oxc_semantic::{Scoping, SymbolId};

pub(super) fn scan_jsx(
    stmts: &[Statement<'_>],
    scope: &UnitScope,
    scoping: &Scoping,
    file_facts: &FilePendingFacts,
    unit: &mut UnitFacts,
) {
    let mut walker = JsxWalker {
        scope,
        scoping,
        file_facts,
        unit,
        rows: Vec::new(),
        row_eq_aliases: FxHashMap::default(),
    };
    for stmt in stmts {
        walker.visit_statement(stmt);
    }
}

pub(super) struct JsxWalker<'a> {
    pub(super) scope: &'a UnitScope,
    pub(super) scoping: &'a Scoping,
    pub(super) file_facts: &'a FilePendingFacts,
    pub(super) unit: &'a mut UnitFacts,
    rows: Vec<String>,
    pub(super) row_eq_aliases: FxHashMap<SymbolId, (ValueSource, RowKey)>,
}

impl JsxWalker<'_> {
    fn inspect_opening(&mut self, opening: &JSXOpeningElement<'_>) {
        let mut guard_eq: Option<(ValueSource, RowKey, u32)> = None;
        let mut guard_prop: Option<(String, u32)> = None;
        let mut global_locks = Vec::new();
        let mut action: Option<ActionCall> = None;
        let mut child_props = Vec::new();
        let is_component = !matches!(opening.name, JSXElementName::Identifier(_));

        for attr in &opening.attributes {
            let JSXAttributeItem::Attribute(a) = attr else {
                continue;
            };
            let oxc_ast::ast::JSXAttributeName::Identifier(attr_name) = &a.name else {
                continue;
            };
            let pname = attr_name.name.as_str();
            let Some(JSXAttributeValue::ExpressionContainer(c)) = &a.value else {
                continue;
            };
            let Some(expr) = c.expression.as_expression() else {
                continue;
            };
            if let Some(sym) = symbol_of(expr, self.scoping) {
                if let Some(&state_id) = self.scope.setter_syms.get(&sym) {
                    self.unit.setter_escapes.push(SetterEscape {
                        state_id,
                        line: a.span.start as usize,
                    });
                }
            }
            if props::is_guard_prop(pname) {
                collect_bare_global_locks(expr, self.scope, self.scoping, &mut global_locks);
                if let Some((src, key)) = self.extract_eq_row(expr) {
                    guard_eq = Some((src, key, a.span.start));
                } else {
                    guard_prop = global_locks.iter().rev().find_map(|lock| match lock {
                        ValueSource::Prop(p) => Some((p.clone(), a.span.start)),
                        _ => None,
                    });
                }
            }
            if props::is_action_prop(pname) {
                if let Some(act) = self.extract_action(expr) {
                    action = Some(act);
                }
            }
            if is_component {
                child_props.push((
                    pname.to_owned(),
                    self.classify_child_prop(a.span.start, expr),
                ));
            }
        }

        if let Some((source, row_key, start)) = guard_eq {
            self.unit.guards.push(RowGuard {
                line: start as usize,
                in_list: matches!(&row_key,RowKey::Path(root,_) if self.rows.contains(root)),
                kind: GuardKind::EqRow { source, row_key },
                global_locked_sources: global_locks,
                action,
            });
        } else if let Some((prop, start)) = guard_prop {
            self.unit.guards.push(RowGuard {
                line: start as usize,
                in_list: !self.rows.is_empty(),
                kind: GuardKind::PropBool { prop },
                global_locked_sources: global_locks,
                action,
            });
        }

        if is_component {
            if let Some(target) = self.opening_target(&opening.name) {
                self.unit.child_uses.push(ChildUse {
                    target,
                    line: opening.span.start as usize,
                    in_list: !self.rows.is_empty(),
                    props: child_props,
                });
            }
        }
    }

    fn classify_child_prop(&mut self, start: u32, expr: &Expression<'_>) -> PropVal {
        let mut prop_locks = Vec::new();
        if let Some((src, key)) = self.extract_eq_row(expr) {
            collect_bare_global_locks(expr, self.scope, self.scoping, &mut prop_locks);
            if prop_locks.contains(&src) {
                return PropVal::GlobalBusy(src);
            }
            if !matches!(&key,RowKey::Path(root,_) if self.rows.contains(root)) {
                return PropVal::Unknown;
            }
            PropVal::EqRow {
                source: src,
                row_key: key,
                line: start as usize,
            }
        } else if is_global_lock_expr(expr, self.scope, self.scoping, &mut prop_locks)
            && !prop_locks.is_empty()
        {
            PropVal::GlobalBusy(prop_locks.remove(0))
        } else if matches!(
            unwrap_expr(expr),
            Expression::ArrowFunctionExpression(_) | Expression::FunctionExpression(_)
        ) {
            self.extract_action(expr)
                .map(PropVal::Action)
                .unwrap_or(PropVal::Unknown)
        } else if let Some(src) = resolve_source(expr, self.scope, self.scoping) {
            PropVal::Source(src)
        } else {
            PropVal::Unknown
        }
    }
}

impl<'a> Visit<'a> for JsxWalker<'_> {
    fn visit_call_expression(&mut self, call: &oxc_ast::ast::CallExpression<'a>) {
        let is_map = matches!(
            unwrap_expr(&call.callee),
            Expression::StaticMemberExpression(m)
                if matches!(m.property.name.as_str(), "map" | "flatMap")
        );
        if let Some(root) = is_map.then(|| props::map_binding(call)).flatten() {
            self.rows.push(root);
            oxc_ast_visit::walk::walk_call_expression(self, call);
            self.rows.pop();
            return;
        }
        oxc_ast_visit::walk::walk_call_expression(self, call);
    }

    fn visit_variable_declarator(&mut self, decl: &VariableDeclarator<'a>) {
        if let (BindingPattern::BindingIdentifier(id), Some(init)) = (&decl.id, &decl.init) {
            if let Some(eq_row) = self.extract_eq_row(init) {
                self.row_eq_aliases.insert(id.symbol_id(), eq_row);
            }
        }
        oxc_ast_visit::walk::walk_variable_declarator(self, decl);
    }

    fn visit_jsx_opening_element(&mut self, opening: &JSXOpeningElement<'a>) {
        self.inspect_opening(opening);
        oxc_ast_visit::walk::walk_jsx_opening_element(self, opening);
    }
}

//! JSX traversal for row guards, child component uses, and list iteration.

mod props;
mod rows;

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
    Expression, JSXAttributeItem, JSXAttributeValue, JSXElementName, JSXOpeningElement, Statement,
};
use oxc_ast_visit::Visit;
use oxc_semantic::{Scoping, SymbolId};

pub(super) fn scan_jsx(
    stmts: &[Statement<'_>],
    expression: Option<&Expression<'_>>,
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
        named: rows::named_callbacks(stmts, scoping),
        cell: false,
        key_aliases: scope
            .prop_syms
            .iter()
            .map(|(sym, name)| {
                (
                    format!("sym:{}", sym.index()),
                    RowKey::Path(format!("prop:{name}"), Vec::new()),
                )
            })
            .collect(),
        row_eq_aliases: FxHashMap::default(),
    };
    if let Some(expr) = expression {
        walker.visit_expression(expr);
    }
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
    named: no_mistakes_core::fx::FxHashSet<SymbolId>,
    cell: bool,
    key_aliases: FxHashMap<String, RowKey>,
    row_eq_aliases: FxHashMap<SymbolId, Vec<(ValueSource, RowKey)>>,
}

impl JsxWalker<'_> {
    fn inspect_opening(&mut self, opening: &JSXOpeningElement<'_>) {
        let mut guards = Vec::new();
        let mut keys = Vec::new();
        let mut guard_prop = None;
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
            let comparisons = self.extract_eq_rows(expr);
            if pname == "disabled" {
                collect_bare_global_locks(expr, self.scope, self.scoping, &mut global_locks);
                guard_prop = Some(a.span.start);
            }
            if matches!(pname, "disabled" | "aria-disabled") {
                guards.extend(
                    comparisons
                        .iter()
                        .map(|(src, key)| (src.clone(), key.clone(), a.span.start)),
                );
            }
            if props::is_action_prop(pname) && !self.absent_action(expr) {
                action = Some(self.extract_action(expr).unwrap_or(ActionCall::Unknown));
            }
            if is_component {
                if let Some(key) = self.row_key(expr).filter(|k| {
                    self.repeated(k)
                        || matches!(k,RowKey::Path(root,_) if root.starts_with("prop:"))
                }) {
                    keys.push((pname.to_owned(), key));
                }
                if comparisons.is_empty() {
                    child_props.push((pname.to_owned(), self.classify_child_prop(expr)));
                } else {
                    let mut locks = Vec::new();
                    collect_bare_global_locks(expr, self.scope, self.scoping, &mut locks);
                    for (source, key) in comparisons {
                        if self.repeated(&key) {
                            child_props.push((
                                pname.to_owned(),
                                PropVal::EqRow {
                                    source,
                                    row_key: if self.cell { RowKey::Unknown } else { key },
                                    locks: locks.clone(),
                                    line: a.span.start as usize,
                                },
                            ));
                        }
                    }
                }
            }
        }

        for (source, row_key, start) in guards {
            self.unit.guards.push(RowGuard {
                line: start as usize,
                in_list: self.repeated(&row_key),
                kind: GuardKind::EqRow {
                    source,
                    row_key: if self.cell { RowKey::Unknown } else { row_key },
                },
                global_locked_sources: global_locks.clone(),
                action: action.clone(),
            });
        }
        if let Some(start) = guard_prop {
            self.unit.guards.push(RowGuard {
                line: start as usize,
                in_list: !self.rows.is_empty(),
                kind: GuardKind::PropBool,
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
                    keys,
                });
            }
        }
    }

    fn classify_child_prop(&mut self, expr: &Expression<'_>) -> PropVal {
        let mut prop_locks = Vec::new();
        if is_global_lock_expr(expr, self.scope, self.scoping, &mut prop_locks)
            && !prop_locks.is_empty()
        {
            PropVal::GlobalBusy(prop_locks)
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

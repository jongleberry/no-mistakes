//! The local values behind a call's SQL argument, when that argument is a name.
use super::Span;
use crate::codebase::postgres::embedded::query_text_alternatives;
use crate::codebase::postgres::sql_identifier_syntax::{literal_sql, non_string_literal};
use crate::codebase::ts_source::unwrap_ts_wrappers;
use oxc_ast::ast::{
    AssignmentTarget, BindingPattern, Expression, IdentifierReference, ObjectPropertyKind, Program,
};
use oxc_ast::AstKind;
use oxc_semantic::{Semantic, SemanticBuilder, SymbolId};
use oxc_span::GetSpan;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Default)]
pub(super) struct Values {
    /// Empty when the name has no local value, as with a parameter or an import.
    pub(super) spans: BTreeSet<Span>,
    /// Some value is more than fixed text, or low effort did not follow it, so recovered SQL
    /// cannot stand in for it.
    pub(super) dynamic: bool,
    /// Some name on the way has no local value.
    pub(super) unbound: bool,
    /// Low effort lists fewer values for this call.
    pub(super) past_low: bool,
}

impl Values {
    /// Low effort follows constants only. It stops at a `let` or a query object, and what it lists
    /// for an alias of a parameter equals what it lists for an alias of a `let`.
    /// Returns whether these values say more than `inits`, and adds `inits` to them.
    pub(super) fn extend_past(&mut self, inits: &[Span]) -> bool {
        self.past_low = self.unbound || self.spans.iter().any(|span| !inits.contains(span));
        // The SQL that low effort recovered leaves out what it did not follow.
        self.dynamic |= self.past_low;
        self.spans.extend(inits);
        self.past_low
    }
}

pub(super) fn collect(program: &Program<'_>, calls: &BTreeSet<Span>) -> BTreeMap<Span, Values> {
    if calls.is_empty() {
        return BTreeMap::new();
    }
    let built = SemanticBuilder::new().with_build_nodes(true).build(program);
    let semantic = &built.semantic;
    semantic
        .nodes()
        .iter()
        .filter_map(|node| {
            let AstKind::CallExpression(call) = node.kind() else {
                return None;
            };
            let at = (call.span.start, call.span.end);
            let argument = call.arguments.first()?.as_expression()?;
            if !calls.contains(&at) {
                return None;
            }
            Some((at, values(semantic, argument)?))
        })
        .collect()
}

fn values<'a>(semantic: &Semantic<'a>, argument: &'a Expression<'a>) -> Option<Values> {
    let mut values = Values::default();
    let mut seen = BTreeSet::new();
    let mut pending = names(argument);
    if pending.is_empty() {
        return None;
    }
    while let Some(name) = pending.pop() {
        let symbol = name
            .reference_id
            .get()
            .and_then(|id| semantic.scoping().get_reference(id).symbol_id());
        let assigned = symbol.map_or_else(Vec::new, |symbol| assigned(semantic, symbol));
        values.unbound |= assigned.is_empty();
        if symbol.is_some_and(|symbol| !seen.insert(symbol)) {
            continue;
        }
        for (span, value) in assigned {
            values.spans.insert(span);
            values.dynamic |= !fixed(value);
            pending.extend(names(value));
        }
    }
    values.dynamic |= values.unbound;
    Some(values)
}

/// Names that can supply the SQL text, directly or as the `text` of a query object.
fn names<'a>(expression: &'a Expression<'a>) -> Vec<&'a IdentifierReference<'a>> {
    let mut names = Vec::new();
    query_text_alternatives(expression, |choice| match unwrap_ts_wrappers(choice) {
        Expression::Identifier(name) => names.push(&**name),
        Expression::ObjectExpression(object) => {
            for property in &object.properties {
                let ObjectPropertyKind::ObjectProperty(property) = property else {
                    continue;
                };
                if property.key.static_name().is_some_and(|key| key == "text") {
                    query_text_alternatives(&property.value, |text| {
                        if let Expression::Identifier(name) = unwrap_ts_wrappers(text) {
                            names.push(&**name);
                        }
                    });
                }
            }
        }
        _ => {}
    });
    names
}

/// The initializer and every later assignment of a local variable.
fn assigned<'a>(semantic: &Semantic<'a>, symbol: SymbolId) -> Vec<(Span, &'a Expression<'a>)> {
    let scoping = semantic.scoping();
    let nodes = semantic.nodes();
    let AstKind::VariableDeclarator(declarator) = nodes.kind(scoping.symbol_declaration(symbol))
    else {
        return Vec::new();
    };
    if !matches!(declarator.id, BindingPattern::BindingIdentifier(_)) {
        return Vec::new();
    }
    let writes = scoping
        .get_resolved_references(symbol)
        .filter(|reference| reference.is_write())
        .filter_map(|reference| match nodes.parent_kind(reference.node_id()) {
            AstKind::AssignmentExpression(write)
                if matches!(write.left, AssignmentTarget::AssignmentTargetIdentifier(_)) =>
            {
                Some((span(write.span), &write.right))
            }
            _ => None,
        });
    let initial = declarator.init.iter().map(|init| (span(init.span()), init));
    initial.chain(writes).collect()
}

fn fixed(value: &Expression<'_>) -> bool {
    let mut fixed = true;
    query_text_alternatives(value, |choice| {
        fixed &= matches!(unwrap_ts_wrappers(choice), Expression::Identifier(_))
            || non_string_literal(choice)
            || literal_sql(choice).is_some();
    });
    fixed
}

fn span(span: oxc_span::Span) -> Span {
    (span.start, span.end)
}

//! SQL at a library call that no executor call records, in the function that opens
//! the transaction: `beginTransaction({ query: tx }, async (inner) => inner(sql))`
//! and `cursorRows(sql, { ...options })`.

use super::body::{BodyWalker, TrackedBinding};
use super::body_library::callback_parameter;
use super::library_statements::LibraryStatements;
use super::{ExecutorSlot, HelperCallee, InventoryEffect, InventoryHelpers};
use crate::fx::FxHashSet;
use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{CallExpression, Expression, Program};
use oxc_ast_visit::{walk, Visit};
use oxc_span::Span;

/// Asks the main walk to keep the SQL of each call that can be one of these. The
/// callback of any function of the `library` counts, as in `library_call`.
pub(super) fn request(
    program: &Program<'_>,
    library: &FxHashSet<String>,
    statements: &LibraryStatements,
    out: &mut InventoryHelpers,
) {
    if library.is_empty() {
        return;
    }
    let mut scan = Scan {
        library,
        statements,
        joined: Vec::new(),
        out,
    };
    scan.visit_program(program);
}

struct Scan<'s> {
    library: &'s FxHashSet<String>,
    statements: &'s LibraryStatements,
    /// The parameters of the transaction callbacks around the current node.
    joined: Vec<String>,
    out: &'s mut InventoryHelpers,
}

impl<'a> Visit<'a> for Scan<'_> {
    fn visit_call_expression(&mut self, call: &CallExpression<'a>) {
        let (root, member) = match unwrap_ts_wrappers(&call.callee) {
            Expression::StaticMemberExpression(member) => (
                unwrap_ts_wrappers(&member.object),
                Some(member.property.name.as_str()),
            ),
            callee => (callee, None),
        };
        let mut joined = None;
        if let Expression::Identifier(id) = root {
            let name = id.name.as_str();
            let declared = matches!(self.statements.get(name), Some(Some(_)));
            let runs = declared || self.joined.iter().any(|joined| joined == name);
            if runs && member.is_none_or(|member| member == "query") {
                let span = (call.span.start, call.span.end);
                self.out.queries.entry(span).or_default();
            }
            if self.library.contains(name) {
                joined = call.arguments.get(1).and_then(|a| a.as_expression());
            }
        }
        let parameter = joined.and_then(callback_parameter);
        self.joined.extend(parameter.map(|id| id.name.to_string()));
        walk::walk_call_expression(self, call);
        if parameter.is_some() {
            self.joined.pop();
        }
    }
}

/// The call, the place of its gap, and the slot of the callee to follow.
type Followed = ((u32, u32), Option<(u32, u32)>, HelperCallee, ExecutorSlot);

/// How the use of a transaction in one of the `places` is followed: SQL that stands
/// there, or a helper that gets the transaction itself.
pub(super) fn followed(effect: &InventoryEffect, places: &[(u32, u32)]) -> Option<Followed> {
    let inside = |span: &(u32, u32)| {
        places
            .iter()
            .any(|place| place.0 <= span.0 && span.1 <= place.1)
    };
    match effect {
        InventoryEffect::DirectSql { origin, call_span }
            if inside(call_span)
                && super::opened::property(origin).is_none_or(|name| name == "query") =>
        {
            let statement = HelperCallee::Statement(*call_span);
            Some((*call_span, None, statement, ExecutorSlot::Positional(0)))
        }
        InventoryEffect::ForwardCall {
            origin,
            call_span,
            gap,
            callee: Some(callee),
            target_slot: slot @ ExecutorSlot::Positional(_),
            ..
        } if inside(call_span) && super::opened::property(origin).is_none() => {
            Some((*call_span, *gap, callee.clone(), slot.clone()))
        }
        _ => None,
    }
}

impl<'a> BodyWalker<'a, '_> {
    /// SQL that `callee` runs itself. No rule reads SQL run through a field of a
    /// local object, `options.query(sql)`, so that is a gap.
    pub(super) fn record_direct(
        &mut self,
        callee: &Expression<'a>,
        held: TrackedBinding,
        span: Span,
    ) {
        let mut root = unwrap_ts_wrappers(callee);
        while let Expression::StaticMemberExpression(member) = root {
            root = unwrap_ts_wrappers(&member.object);
        }
        if self.known_fields(root).is_some() {
            self.mark_unresolved(held, span);
        } else {
            self.helper.effects.push(InventoryEffect::DirectSql {
                origin: held.origin,
                call_span: (span.start, span.end),
            });
        }
    }
}

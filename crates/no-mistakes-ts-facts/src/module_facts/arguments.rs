//! Bounded invocation-local literal facts; never evaluate source code.
use crate::fx::{FxHashMap, FxHashSet};
use oxc_ast::{
    ast::{
        Argument, BindingPattern, Expression, IdentifierReference, ObjectExpression,
        ObjectPropertyKind, UnaryOperator, VariableDeclarator,
    },
    AstKind,
};
use oxc_semantic::Semantic;
use serde_json::Value;
mod absent;
mod aliases;
mod instance_properties;
use aliases::AliasSafety;
pub use instance_properties::{InstancePropertyEvidence, InstancePropertyValue};
mod path_origin;
mod path_origin_equality;
mod path_value;
mod provenance;
pub use provenance::registry_dispatch::is_name;
#[path = "arguments/provenance/pass_through_writes.rs"]
mod transparent_writes;
pub use transparent_writes::{
    transparent_receiver_writes, transparent_receiver_writes_from_program,
};
mod captured_env;
pub use captured_env::CapturedEnv;
mod conditional_place;
pub use conditional_place::ConditionalPlace;
mod glob_array_pattern;
pub use glob_array_pattern::GlobArrayPattern;
mod env_diagnostic;
pub use env_diagnostic::EnvDiagnostic;
mod tagged_template;
mod types;
mod value;
pub use types::{
    line_in, ArgumentText, ArgumentValue, ArgumentValues, ArrayGuard, EnvWrite, MemberEffect,
    PathAnchor, PathDefault, PathOrigin, PathProvenance, PathValueKind, RouteKind, RouteSite,
    SuffixChoice, WriteScope,
};
pub(super) fn collect(
    semantic: &Semantic<'_>,
    facts: &super::TypeScriptModuleFacts,
) -> (FxHashMap<u32, ArgumentValues>, PathProvenance) {
    let names: FxHashSet<_> = facts
        .exports
        .iter()
        .filter(|e| e.specifier.is_none() && !e.type_only)
        .map(|e| e.local.as_str())
        .collect();
    let roots: FxHashSet<_> = facts
        .scopes
        .iter()
        .filter(|s| s.parent_id.is_none())
        .map(|s| s.id)
        .collect();
    let exported: FxHashSet<_> = facts
        .bindings
        .iter()
        .filter(|b| roots.contains(&b.scope_id) && names.contains(b.name.as_str()))
        .map(|b| b.id)
        .collect();
    let temp_factories = path_origin::temp_factories(semantic, facts);
    let imported = path_origin::imported_locals(facts);
    let mut immutable = AliasSafety::default();
    if path_origin::path_loaded_without_bindings(facts) {
        immutable.default_path_members = Some(false);
    }
    let mut provenance =
        provenance::collect(semantic, facts, &exported, &temp_factories, &mut immutable);
    let mut result = FxHashMap::default();
    let mut dynamic_scope = false;
    for node in semantic.nodes().iter() {
        if matches!(node.kind(), AstKind::WithStatement(_)) {
            dynamic_scope = true;
        }
        if let AstKind::CallExpression(call) = node.kind() {
            if let Expression::Identifier(id) = call.callee.get_inner_expression() {
                if id.name == "eval"
                    && id
                        .reference_id
                        .get()
                        .is_some_and(|r| semantic.scoping().get_reference(r).symbol_id().is_none())
                {
                    dynamic_scope = true;
                }
            }
        }
        let (offset, arguments, callee, new_callee) = match node.kind() {
            AstKind::CallExpression(call) => (call.span.start, &call.arguments, Some(call), None),
            AstKind::NewExpression(call) => {
                (call.span.start, &call.arguments, None, Some(&call.callee))
            }
            AstKind::TaggedTemplateExpression(tagged) => {
                let mut projector = Projector {
                    semantic,
                    call_offset: tagged.span.start,
                    remaining: 256,
                    exported: &exported,
                    immutable: &mut immutable,
                    temp_factories: &temp_factories,
                };
                result.insert(
                    tagged.span.start,
                    tagged_template::collect_values(&mut projector, node.id(), tagged),
                );
                continue;
            }
            _ => continue,
        };
        const CALL_BUDGET: usize = 256;
        let mut projector = Projector {
            semantic,
            call_offset: offset,
            remaining: CALL_BUDGET,
            exported: &exported,
            immutable: &mut immutable,
            temp_factories: &temp_factories,
        };
        let mut spread = false;
        let spread_from = arguments
            .iter()
            .position(|argument| argument.as_expression().is_none());
        let values: Vec<_> = arguments
            .iter()
            .take(32)
            .map(|argument| {
                let Some(expression) = argument.as_expression() else {
                    spread = true;
                    return ArgumentValue::Unknown;
                };
                if spread {
                    ArgumentValue::Unknown
                } else {
                    projector.value(expression, 0)
                }
            })
            .collect();
        // A large unrelated literal must not prevent classification of a
        // runtime delay. Bound the flag pass separately and charge its work
        // against the remaining budget for subsequent projections.
        let remaining = projector.remaining;
        projector.remaining = CALL_BUDGET;
        let (absent, non_numeric, incomplete) =
            projector.collect_delay_slot_flags(arguments, spread_from, &values);
        projector.remaining = remaining.saturating_sub(CALL_BUDGET - projector.remaining);
        if !incomplete.is_empty() {
            provenance.incomplete_delay_args.insert(offset, incomplete);
        }
        if !absent.is_empty() {
            provenance.absent_or_non_finite_args.insert(offset, absent);
        }
        if !non_numeric.is_empty() {
            provenance.non_numeric_args.insert(offset, non_numeric);
        }
        if let Some(evidence) = projector.collect_instance_properties(node.id()) {
            provenance.instance_properties.insert(offset, evidence);
        }
        if new_callee.is_some_and(|c| instance_properties::is_call_derived_construct(semantic, c)) {
            provenance.call_derived_constructs.insert(offset);
        }
        let mut arguments = ArgumentValues {
            values,
            spread_from,
            path: None,
        };
        arguments.path = callee
            .and_then(|call| projector.call_path(call, &imported, &arguments, &mut provenance))
            .map(|origin| projector.immutable.share_origin(origin));
        result.insert(offset, arguments);
    }
    if dynamic_scope {
        provenance.dynamic_scope = true;
        provenance.call_guards.clear();
        provenance.absent_or_non_finite_args.clear();
        provenance.non_numeric_args.clear();
        provenance.incomplete_delay_args.clear();
        provenance.instance_properties.clear();
        provenance.call_derived_constructs.clear();
        for call in result.values_mut() {
            call.values.fill(ArgumentValue::Unknown);
            call.spread_from = Some(0);
            call.path = call
                .path
                .take()
                .map(|_| immutable.share_origin(PathOrigin::unknown()));
        }
    }
    (result, provenance)
}
struct Projector<'a, 's> {
    semantic: &'s Semantic<'a>,
    call_offset: u32,
    remaining: usize,
    exported: &'s FxHashSet<usize>,
    immutable: &'s mut AliasSafety,
    temp_factories: &'s path_origin::TempFactories,
}

//! References to the global `process` that could change `process.env` in a way
//! the write recorder does not name. Recall first: anything but a plain read poisons.
use super::super::PathProvenance;
use oxc_ast::{
    ast::{BindingPattern, IdentifierReference},
    AstKind,
};
use oxc_semantic::{AstNodes, Semantic};
use oxc_span::{GetSpan, Span};
use oxc_syntax::node::NodeId;
use oxc_syntax::operator::{BinaryOperator, UnaryOperator};

const PROCESS_MODULES: [&str; 4] = ["process", "node:process", "vm", "node:vm"];

pub(super) fn poison_process_imports(
    facts: &super::super::super::TypeScriptModuleFacts,
    out: &mut PathProvenance,
) {
    let imported = facts
        .imports
        .iter()
        .any(|import| PROCESS_MODULES.contains(&import.specifier.as_str()));
    let reexported = facts.exports.iter().any(|export| {
        export
            .specifier
            .as_deref()
            .is_some_and(|specifier| PROCESS_MODULES.contains(&specifier))
    });
    if imported || reexported {
        out.poison_env();
    }
}

/// `require("process")` and `import("process")`: another route to the real `env`.
pub(super) fn poison_process_loads(source: &str, out: &mut PathProvenance) {
    if PROCESS_MODULES.contains(&source) || super::vi_refs::RUNNER_MODULES.contains(&source) {
        out.poison_env();
    }
}

pub(super) fn poison_name(
    name: &str,
    semantic: &Semantic<'_>,
    facts: &super::super::super::TypeScriptModuleFacts,
    node: NodeId,
    out: &mut PathProvenance,
) {
    if name == "unstubAllEnvs" {
        if let Some(scope) = super::resets::cleanup(semantic, facts, node) {
            out.env_resets.push(scope);
            return;
        }
        out.env_unknown_write = true;
    } else if name == "unstubEnvs" {
        out.env_unknown_write = true;
    } else if name == "createRequire" {
        out.poison_env();
    }
}

pub(super) fn from_identifier(
    semantic: &Semantic<'_>,
    node: NodeId,
    id: &IdentifierReference<'_>,
    out: &mut PathProvenance,
) {
    let unresolved = id.reference_id.get().is_some_and(|reference| {
        semantic
            .scoping()
            .get_reference(reference)
            .symbol_id()
            .is_none()
    });
    if !unresolved {
        return;
    }
    let nodes = semantic.nodes();
    let safe = match id.name.as_str() {
        "process" => env_owner_use_is_safe(
            nodes,
            node,
            id.span,
            &super::member_refs::PROCESS_SAFE,
            false,
        ),
        "Bun" => env_owner_use_is_safe(nodes, node, id.span, &super::member_refs::BUN_SAFE, true),
        "globalThis" | "global" | "self" | "window" => global_use_is_safe(nodes, node, id.span),
        "eval" | "Function" => false,
        "require" => require_use_is_safe(nodes, node, id.span),
        "module" => module_use_is_safe(nodes, node, id.span),
        _ => true,
    };
    if !safe {
        out.poison_env();
    }
}

/// Only `typeof` and a read of a listed host API.
fn global_use_is_safe(nodes: &AstNodes<'_>, node: NodeId, span: Span) -> bool {
    match nodes.parent_kind(node) {
        AstKind::StaticMemberExpression(member) => {
            member.object.span() == span
                && super::member_refs::GLOBAL_SAFE.contains(&member.property.name.as_str())
        }
        AstKind::UnaryExpression(unary) => unary.operator == UnaryOperator::Typeof,
        _ => false,
    }
}

/// `require(...)` and `require.resolve`; any other use may load `process` later.
fn require_use_is_safe(nodes: &AstNodes<'_>, node: NodeId, span: Span) -> bool {
    match nodes.parent_kind(node) {
        AstKind::CallExpression(call) => call.callee.span() == span,
        AstKind::StaticMemberExpression(member) => {
            member.object.span() == span && member.property.name == "resolve"
        }
        _ => false,
    }
}

fn module_use_is_safe(nodes: &AstNodes<'_>, node: NodeId, span: Span) -> bool {
    matches!(nodes.parent_kind(node), AstKind::StaticMemberExpression(member)
        if member.object.span() == span && matches!(member.property.name.as_str(), "exports" | "require"))
}

/// Safe reads of `process` / `Bun`: `.env` plain reads, safe members, `typeof`, and safe `Bun` destructuring.
fn env_owner_use_is_safe(
    nodes: &AstNodes<'_>,
    node: NodeId,
    span: Span,
    safe_members: &[&str],
    allow_destruct: bool,
) -> bool {
    let parent = nodes.parent_id(node);
    match nodes.kind(parent) {
        AstKind::StaticMemberExpression(member) if member.object.span() == span => {
            let name = member.property.name.as_str();
            if name == "env" {
                env_use_is_safe(nodes, parent)
            } else {
                safe_members.contains(&name)
            }
        }
        AstKind::VariableDeclarator(decl)
            if allow_destruct && decl.init.as_ref().is_some_and(|init| init.span() == span) =>
        {
            matches!(&decl.id, BindingPattern::ObjectPattern(pat) if pat.rest.is_none()
                && pat.properties.iter().all(|prop| !prop.key.is_computed()
                    && crate::ast::property_key_name(&prop.key)
                        .is_some_and(|key| safe_members.contains(&key.as_ref()))))
        }
        AstKind::UnaryExpression(unary) => unary.operator == UnaryOperator::Typeof,
        _ => false,
    }
}

/// How the `process.env` object itself is used: only member reads (writes are
/// recorded separately), copies by spread, and destructuring reads are safe.
fn env_use_is_safe(nodes: &AstNodes<'_>, env: NodeId) -> bool {
    let span = nodes.kind(env).span();
    let parent = nodes.parent_id(env);
    match nodes.kind(parent) {
        AstKind::StaticMemberExpression(member) if member.object.span() == span => {
            !is_pattern_write(nodes, parent)
        }
        AstKind::ComputedMemberExpression(member) if member.object.span() == span => {
            !is_pattern_write(nodes, parent)
        }
        AstKind::SpreadElement(_) => {
            matches!(nodes.parent_kind(parent), AstKind::ObjectExpression(_))
        }
        AstKind::VariableDeclarator(declarator) => {
            matches!(declarator.id, BindingPattern::ObjectPattern(_))
                && declarator
                    .init
                    .as_ref()
                    .is_some_and(|init| init.span() == span)
        }
        AstKind::BinaryExpression(binary) => binary.operator == BinaryOperator::In,
        _ => false,
    }
}

/// A member used as a destructuring, loop, or update target mutates the variable.
fn is_pattern_write(nodes: &AstNodes<'_>, member: NodeId) -> bool {
    matches!(
        nodes.parent_kind(member),
        AstKind::ArrayAssignmentTarget(_)
            | AstKind::ObjectAssignmentTarget(_)
            | AstKind::AssignmentTargetRest(_)
            | AstKind::AssignmentTargetWithDefault(_)
            | AstKind::AssignmentTargetPropertyProperty(_)
            | AstKind::UpdateExpression(_)
            | AstKind::ForInStatement(_)
            | AstKind::ForOfStatement(_)
    )
}

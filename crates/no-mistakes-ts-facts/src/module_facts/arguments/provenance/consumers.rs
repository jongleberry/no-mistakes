use super::super::{line_in, ArgumentValue, PathProvenance, Projector, RouteKind, RouteSite};
use crate::module_facts::modules::imports_namespace::value_members;
use oxc_ast::ast::{Argument, CallExpression, Expression};
use oxc_semantic::Semantic;

const LOADERS: [&str; 8] = [
    "importActual",
    "importMock",
    "requireActual",
    "requireMock",
    "mock",
    "doMock",
    "unmock",
    "doUnmock",
];

pub(super) fn from_call(
    projector: &mut Projector<'_, '_>,
    call: &CallExpression<'_>,
    out: &mut PathProvenance,
) {
    let loads = match call.callee.get_inner_expression() {
        Expression::Identifier(callee) => callee.name == "require",
        Expression::StaticMemberExpression(callee) => {
            callee.property.name == "require" || LOADERS.contains(&callee.property.name.as_str())
        }
        _ => false,
    };
    if loads {
        let source = call.arguments.first().and_then(Argument::as_expression);
        if !matches!(
            source.map(Expression::get_inner_expression),
            Some(Expression::ImportExpression(_))
        ) {
            from_source(projector, source, out, call.span.start, load_kind(call));
        }
    }
}

fn load_kind(call: &CallExpression<'_>) -> RouteKind {
    match call.callee.get_inner_expression() {
        Expression::StaticMemberExpression(callee)
            if matches!(
                callee.property.name.as_str(),
                "mock" | "doMock" | "unmock" | "doUnmock"
            ) =>
        {
            RouteKind::ViMock
        }
        Expression::StaticMemberExpression(callee)
            if matches!(callee.property.name.as_str(), "importActual" | "importMock") =>
        {
            RouteKind::ViImport
        }
        _ => RouteKind::Require,
    }
}

pub(super) fn from_source(
    projector: &mut Projector<'_, '_>,
    source: Option<&Expression<'_>>,
    out: &mut PathProvenance,
    start: u32,
    kind: RouteKind,
) -> bool {
    match source.map(|source| projector.value(source, 0)) {
        Some(ArgumentValue::Scalar(serde_json::Value::String(text))) => {
            super::process_refs::poison_process_loads(&text, out);
            out.unsafe_modules.insert(text.clone());
            out.route_sites.push(RouteSite::at(
                projector.semantic.source_text(),
                start,
                kind,
                text,
            ));
            true
        }
        _ => {
            out.modules_unknown = true;
            out.poison_env();
            let line = line_in(projector.semantic.source_text(), start);
            out.unknown_load = Some(out.unknown_load.map_or(line, |prev| prev.min(line)));
            out.route_sites.push(RouteSite::at(
                projector.semantic.source_text(),
                start,
                kind,
                String::new(),
            ));
            false
        }
    }
}

pub(super) fn from_facts(
    facts: &super::super::super::TypeScriptModuleFacts,
    semantic: &Semantic<'_>,
    out: &mut PathProvenance,
) {
    let source = semantic.source_text();
    let mut stable = None;
    for import in &facts.imports {
        let unsafe_binding = import.bindings.iter().any(|binding| {
            !binding.type_only
                && (binding.kind != "named"
                    || binding.imported == "default"
                    || out.value_refs.contains(&binding.local))
        });
        if unsafe_binding {
            out.unsafe_modules.insert(import.specifier.clone());
        }
        let line = line_in(source, import.span.start);
        out.import_lines
            .entry(import.specifier.clone())
            .and_modify(|prior| *prior = (*prior).min(line))
            .or_insert(line);
        for binding in import.bindings.iter().filter(|binding| !binding.type_only) {
            let kind = if binding.kind == "namespace" {
                Some(RouteKind::Namespace)
            } else if binding.kind == "default" || binding.imported == "default" {
                Some(RouteKind::Default)
            } else {
                None
            };
            if let Some(kind) = kind {
                if kind == RouteKind::Namespace {
                    // The graph also records qualified types. Only value reads
                    // can pass a runtime argument to a scan helper.
                    let selected = value_members(semantic, &binding.local).or_else(|| {
                        let names = facts.spy_members.get(&binding.binding_id)?;
                        // A spy can call through with the namespace as receiver.
                        // Require the same receiver proof as a method call.
                        (*stable.get_or_insert_with(|| stable_spies(semantic, facts)))
                            .then(|| (names.clone(), names.iter().cloned().collect()))
                    });
                    if let Some(names) = selected {
                        out.namespace_selectors.insert(binding.span.start, names);
                    }
                }
                out.route_sites.push(RouteSite::at(
                    source,
                    binding.span.start,
                    kind,
                    import.specifier.clone(),
                ));
            }
        }
    }
    for export in &facts.exports {
        if export.type_only || export.local != "*" || export.exported == "*" {
            continue;
        }
        if let Some(specifier) = &export.specifier {
            out.unsafe_modules.insert(specifier.clone());
            out.route_sites.push(RouteSite::at(
                source,
                export.span.start,
                RouteKind::Namespace,
                specifier.clone(),
            ));
        }
    }
}

// spy_members already proved the Vitest import and literal member keys.
// Only trust direct, non-optional calls on an unmodified helper.
fn stable_spies(
    semantic: &Semantic<'_>,
    facts: &super::super::super::TypeScriptModuleFacts,
) -> bool {
    use oxc_ast::AstKind;
    use oxc_span::GetSpan;
    let scope = semantic.scoping();
    let nodes = semantic.nodes();
    facts.imports.iter().filter(|import| import.specifier == "vitest")
        .flat_map(|import| &import.bindings)
        .filter(|binding| matches!(binding.imported.as_str(), "vi" | "vitest"))
        .all(|binding| {
            let Some(symbol) = scope.get_binding(scope.root_scope_id(), binding.local.as_str().into()) else {
                return false;
            };
            scope.get_resolved_references(symbol).all(|usage| {
                let access = nodes.parent_node(usage.node_id());
                matches!(access.kind(), AstKind::StaticMemberExpression(member)
                    if !member.optional && matches!(nodes.parent_kind(access.id()),
                        AstKind::CallExpression(call) if !call.optional && call.callee.span() == member.span))
            })
        })
}

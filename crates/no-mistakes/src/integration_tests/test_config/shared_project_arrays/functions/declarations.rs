use oxc_ast::{
    ast::{BindingPattern, Declaration, FormalParameters, FunctionBody, Program, Statement},
    AstKind,
};
use oxc_span::{GetSpan, Span};
use std::collections::BTreeMap;

/// Return the last matching top-level or exported function implementation and its parameters.
pub(super) fn body_and_params<'a>(
    program: &'a Program<'a>,
    name: &str,
) -> Option<(&'a FunctionBody<'a>, &'a FormalParameters<'a>)> {
    let mut found = None;
    for statement in &program.body {
        let function = match statement {
            Statement::FunctionDeclaration(function) => function,
            Statement::ExportDeclaration(export) => match &export.declaration {
                Declaration::FunctionDeclaration(function) => function,
                _ => continue,
            },
            _ => continue,
        };
        if let (Some(id), Some(body)) = (&function.id, &function.body) {
            if id.name == name {
                found = Some((body.as_ref(), function.params.as_ref()));
            }
        }
    }
    found
}

/// Index every module binding except imports. Only record a span when the
/// initializer or function body accounts for the entire declaration.
pub(super) fn collect(program: &Program<'_>) -> BTreeMap<String, Option<Span>> {
    let semantic = oxc_semantic::SemanticBuilder::new()
        .with_build_nodes(true)
        .build(program)
        .semantic;
    let symbols = semantic.scoping();
    let mut declarations = BTreeMap::new();
    for (name, &id) in symbols.get_bindings(symbols.root_scope_id()) {
        if symbols.symbol_flags(id).is_import() {
            continue;
        }
        let span = if symbols.symbol_is_mutated(id) || !symbols.symbol_redeclarations(id).is_empty()
        {
            None
        } else {
            match semantic.nodes().kind(symbols.symbol_declaration(id)) {
                AstKind::VariableDeclarator(var)
                    if matches!(var.id, BindingPattern::BindingIdentifier(_)) =>
                {
                    var.init.as_ref().map(GetSpan::span)
                }
                AstKind::Function(f) if !f.params.has_parameter() => {
                    f.body.as_ref().map(|body| body.span)
                }
                _ => None,
            }
        };
        declarations.insert(name.to_string(), span);
    }
    declarations
}

pub(in super::super) fn imported_scope<'a>(
    program: &'a Program<'a>,
    path: &std::path::Path,
    playwright: bool,
) -> (
    super::super::ExprMap<'a>,
    super::FnMap<'a>,
    std::collections::BTreeSet<String>,
) {
    use crate::integration_tests::test_config::shared;
    let mut bindings = shared::top_level_object_bindings(program);
    if !playwright {
        return (
            bindings,
            super::top_level_function_bodies(program),
            shared::reassigned_program_names(program),
        );
    }
    let mut written = shared::reassigned_program_names(program);
    let original = bindings.clone();
    // An opaque call can mutate an array but only receives a copy of a primitive.
    // Direct writes include initialized redeclarations, even for string literals.
    crate::playwright::playwright_config::filter_runner_bindings(
        program,
        &mut bindings,
        path,
        None,
        |name, direct| {
            direct || !super::super::context::is_stable_primitive(name, &original, &written)
        },
    );
    written.extend(
        original
            .into_keys()
            .filter(|name| !bindings.contains_key(name)),
    );
    super::filter_helpers(program, &mut bindings);
    let mut functions = super::parameterless_functions(program);
    functions.bodies.retain(|name, _| !written.contains(name));
    (bindings, functions, written)
}

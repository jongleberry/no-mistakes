use oxc_ast::{
    ast::{BindingPattern, Declaration, FormalParameters, FunctionBody, Program, Statement},
    AstKind,
};
use oxc_span::{GetSpan, Span};
use std::collections::{BTreeMap, BTreeSet};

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

#[derive(Default)]
pub(super) struct Index {
    locals: BTreeMap<String, Option<Span>>,
    single_use_imports: BTreeSet<String>,
}

impl super::FnMap<'_> {
    fn index(&self) -> &Index {
        self.declarations.get_or_init(|| collect(self.program))
    }

    pub(in crate::integration_tests::test_config) fn declarations(
        &self,
    ) -> &BTreeMap<String, Option<Span>> {
        &self.index().locals
    }

    // Even a constant import can be mutated via another read or alias.
    pub(in crate::integration_tests::test_config) fn single_use_import(&self, name: &str) -> bool {
        self.index().single_use_imports.contains(name)
    }
}

/// Index module bindings. Only record a span when the
/// initializer or function body accounts for the entire declaration.
fn collect(program: &Program<'_>) -> Index {
    let semantic = oxc_semantic::SemanticBuilder::new()
        .with_build_nodes(true)
        .build(program)
        .semantic;
    let symbols = semantic.scoping();
    let mut index = Index::default();
    // A second binding from the same module can expose the very same object,
    // including a namespace import alongside a named import.
    let mut imports = BTreeMap::new();
    for statement in &program.body {
        if let oxc_ast::ast::Statement::ImportDeclaration(import) = statement {
            super::super::add_es_import_bindings(import, &mut imports);
        }
    }
    let mut by_source = BTreeMap::new();
    for (name, import) in imports {
        by_source
            .entry(import.source)
            .and_modify(|local| *local = None)
            .or_insert(Some(name));
    }
    index
        .single_use_imports
        .extend(by_source.into_values().flatten());
    for (name, &id) in symbols.get_bindings(symbols.root_scope_id()) {
        if symbols.symbol_flags(id).is_import() {
            if symbols.get_resolved_reference_ids(id).len() != 1 {
                index.single_use_imports.remove(name.as_str());
            }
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
        index.locals.insert(name.to_string(), span);
    }
    index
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

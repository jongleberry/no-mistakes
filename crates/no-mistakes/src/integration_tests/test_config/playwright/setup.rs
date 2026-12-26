use super::shared;
use crate::integration_tests::types::{VitestSetupDependency, VitestSetupField};
use crate::playwright::playwright_config::ast_nav::{lookup_skipping, Property};
use oxc_ast::ast::{ArrayExpressionElement, Expression, ObjectExpression, Program};
use oxc_span::{GetSpan, Span};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

mod mutated;

/// The runner loads these modules once for the config, outside any project's testDir.
pub(super) fn dependencies<'a>(
    program: &'a Program<'a>,
    object: &'a ObjectExpression<'a>,
    bindings: &BTreeMap<String, &'a Expression<'a>>,
    source: &str,
    path: &Path,
) -> Vec<VitestSetupDependency> {
    let analysis = mutated::analyze(program, bindings, source);
    let stable: BTreeMap<String, &'a Expression<'a>> = bindings
        .iter()
        .filter(|(name, _)| !analysis.mutated.contains(*name))
        .map(|(name, expr)| (name.clone(), *expr))
        .collect();
    let mut setups = Vec::new();
    for field in [
        VitestSetupField::GlobalSetup,
        VitestSetupField::GlobalTeardown,
    ] {
        let mut unresolved = None;
        match lookup_skipping(
            object,
            &stable,
            field.as_str(),
            &Default::default(),
            &mut unresolved,
        ) {
            Property::Unknown(span) if unresolved.is_some_and(|n| analysis.mutated.contains(n)) => {
                let specs = analysis.collect_object_field_specifiers(
                    object,
                    field.as_str(),
                    bindings,
                    source,
                );
                setups.push(dynamic_setup(field, source, span, path, specs));
            }
            Property::Value(property, _) => {
                let value =
                    shared::expression_value(&property.value, &stable).get_inner_expression();
                let mut add = |value: &'a Expression<'a>| {
                    let value = shared::expression_value(value, &stable).get_inner_expression();
                    if let Some(specifier) = shared::optional_string(value, source) {
                        setups.push(literal_setup(field, specifier, property.span, source, path));
                    } else if let Expression::Identifier(id) = value {
                        if analysis.mutated.contains(id.name.as_str()) {
                            let specs = analysis
                                .conservative
                                .get(id.name.as_str())
                                .cloned()
                                .unwrap_or_default();
                            setups.push(dynamic_setup(field, source, value.span(), path, specs));
                        }
                    }
                };
                if let Expression::ArrayExpression(array) = value {
                    for item in &array.elements {
                        if let ArrayExpressionElement::SpreadElement(sp) = item {
                            add(&sp.argument);
                        } else if let Some(expression) = item.as_expression() {
                            add(expression);
                        }
                    }
                } else {
                    add(value);
                }
            }
            _ => {}
        }
    }
    setups
}

fn literal_setup(
    field: VitestSetupField,
    specifier: String,
    span: Span,
    source: &str,
    path: &Path,
) -> VitestSetupDependency {
    setup_dep(
        field,
        Some(specifier),
        None,
        BTreeSet::new(),
        span,
        source,
        path,
    )
}

fn dynamic_setup(
    field: VitestSetupField,
    source: &str,
    span: Span,
    path: &Path,
    conservative_specifiers: BTreeSet<String>,
) -> VitestSetupDependency {
    let snippet = source
        .get(span.start as usize..span.end as usize)
        .unwrap_or("<dynamic>")
        .trim()
        .to_string();
    setup_dep(
        field,
        None,
        Some(snippet),
        conservative_specifiers,
        span,
        source,
        path,
    )
}

fn setup_dep(
    field: VitestSetupField,
    specifier: Option<String>,
    dynamic_expression: Option<String>,
    conservative_specifiers: BTreeSet<String>,
    span: Span,
    source: &str,
    path: &Path,
) -> VitestSetupDependency {
    VitestSetupDependency {
        field,
        specifier,
        dynamic_expression,
        needs_final_catalog_reparse: false,
        unresolved_config_extends: None,
        config_extends_provenance: false,
        resolved_path: None,
        resolution_base: path.parent().unwrap_or(Path::new(".")).to_path_buf(),
        declaration_path: path.to_owned(),
        declaration_line: super::projects::source_line(source, span.start),
        trigger_paths: BTreeSet::from([path.to_owned()]),
        resolver_candidate_paths: BTreeSet::new(),
        conservative_specifiers,
        transitive_trigger_paths: BTreeSet::new(),
    }
}

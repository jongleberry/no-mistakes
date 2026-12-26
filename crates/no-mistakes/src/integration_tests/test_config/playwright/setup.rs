use super::shared;
use crate::integration_tests::types::{VitestSetupDependency, VitestSetupField};
use crate::playwright::playwright_config::ast_nav::{lookup, Property};
use oxc_ast::ast::{Expression, ObjectExpression, Program};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

/// The runner loads these modules once for the config, outside any project's testDir.
pub(super) fn dependencies<'a>(
    program: &'a Program<'a>,
    object: &'a ObjectExpression<'a>,
    bindings: &BTreeMap<String, &'a Expression<'a>>,
    source: &str,
    path: &Path,
) -> Vec<VitestSetupDependency> {
    let mutated = mutated_root_bindings(program, bindings);
    let stable: BTreeMap<String, &'a Expression<'a>> = bindings
        .iter()
        .filter(|(name, _)| !mutated.contains(*name))
        .map(|(name, expr)| (name.clone(), *expr))
        .collect();
    let mut setups = Vec::new();
    for field in [
        VitestSetupField::GlobalSetup,
        VitestSetupField::GlobalTeardown,
    ] {
        let Property::Value(property, _) = lookup(object, &stable, field.as_str()) else {
            continue;
        };
        let value = shared::expression_value(&property.value, &stable).get_inner_expression();
        let mut add = |value: &'a Expression<'a>| {
            let value = shared::expression_value(value, &stable).get_inner_expression();
            let Some(specifier) = shared::optional_string(value, source) else {
                return;
            };
            setups.push(VitestSetupDependency {
                field,
                specifier: Some(specifier),
                dynamic_expression: None,
                needs_final_catalog_reparse: false,
                unresolved_config_extends: None,
                config_extends_provenance: false,
                resolved_path: None,
                resolution_base: Default::default(),
                declaration_path: path.to_owned(),
                declaration_line: super::projects::source_line(source, property.span.start),
                trigger_paths: BTreeSet::from([path.to_owned()]),
                resolver_candidate_paths: BTreeSet::new(),
                conservative_specifiers: BTreeSet::new(),
                transitive_trigger_paths: BTreeSet::new(),
            });
        };
        if let Expression::ArrayExpression(array) = value {
            for item in &array.elements {
                if let Some(expression) = item.as_expression() {
                    add(expression);
                }
            }
        } else {
            add(value);
        }
    }
    setups
}

fn mutated_root_bindings(
    program: &Program<'_>,
    bindings: &BTreeMap<String, &Expression<'_>>,
) -> BTreeSet<String> {
    if bindings.is_empty() {
        return BTreeSet::new();
    }
    let built = oxc_semantic::SemanticBuilder::new().build(program);
    let scoping = built.semantic.scoping();
    bindings
        .keys()
        .filter(|name| {
            scoping
                .get_root_binding(name.as_str().into())
                .is_some_and(|symbol| scoping.symbol_is_mutated(symbol))
        })
        .cloned()
        .collect()
}

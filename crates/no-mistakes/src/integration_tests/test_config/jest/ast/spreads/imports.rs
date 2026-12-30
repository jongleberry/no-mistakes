use crate::integration_tests::test_config::shared_project_arrays as imports;
use super::super::shared;
use crate::codebase::ts_resolver::ImportResolution;
use crate::codebase::ts_source::unwrap_ts_wrappers;
use oxc_ast::ast::{BindingPattern, Expression, Program, Statement};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

pub(super) fn collect_imports(program: &Program<'_>) -> BTreeMap<String, imports::ImportBinding> {
    let mut map = BTreeMap::new();
    for statement in &program.body {
        match statement {
            Statement::ImportDeclaration(import) => {
                imports::add_es_import_bindings(import, &mut map);
            }
            Statement::VariableDeclaration(decl) => {
                for declarator in &decl.declarations {
                    let Some(init) = &declarator.init else {
                        continue;
                    };
                    let Some(source) = literal_require_source(init) else {
                        continue;
                    };
                    add_require_binding(&declarator.id, &source, &mut map);
                }
            }
            _ => {}
        }
    }
    map
}

fn add_require_binding(
    pattern: &BindingPattern<'_>,
    source: &str,
    map: &mut BTreeMap<String, imports::ImportBinding>,
) {
    match pattern {
        BindingPattern::BindingIdentifier(id) => {
            map.insert(
                id.name.to_string(),
                imports::ImportBinding {
                    source: source.to_string(),
                    imported: "default".to_string(),
                },
            );
        }
        BindingPattern::ObjectPattern(obj) => {
            for prop in &obj.properties {
                let Some(imported) = shared::property_key_name(&prop.key) else {
                    continue;
                };
                let value = match &prop.value {
                    BindingPattern::AssignmentPattern(assign) => &assign.left,
                    other => other,
                };
                if let BindingPattern::BindingIdentifier(id) = value {
                    map.insert(
                        id.name.to_string(),
                        imports::ImportBinding {
                            source: source.to_string(),
                            imported,
                        },
                    );
                }
            }
        }
        _ => {}
    }
}

pub(super) fn is_node_modules_path(path: &Path) -> bool {
    path.components()
        .any(|component| component.as_os_str() == "node_modules")
}

pub(super) fn resolve_local_import(
    expr: &Expression<'_>,
    bindings: Option<&BTreeMap<String, &Expression<'_>>>,
    imports: &BTreeMap<String, imports::ImportBinding>,
    resolver: &dyn ImportResolution,
    from_path: &Path,
    ancestors: &BTreeSet<PathBuf>,
) -> Option<(PathBuf, String)> {
    let followed = match bindings {
        Some(bindings) => shared::expression_value(expr, bindings),
        None => expr,
    };
    let unwrapped = unwrap_ts_wrappers(followed);
    let (source, imported) = match unwrapped {
        Expression::Identifier(id) => {
            let import = imports.get(id.name.as_str())?;
            (import.source.as_str(), import.imported.as_str())
        }
        Expression::StaticMemberExpression(member) => {
            let member_name = member.property.name.as_str();
            let obj = match bindings {
                Some(bindings) => shared::expression_value(&member.object, bindings),
                None => &member.object,
            };
            let obj = unwrap_ts_wrappers(obj);
            if let Some(source) = literal_require_source(obj) {
                let resolved = resolver.resolve(&source, from_path)?;
                return (!is_node_modules_path(&resolved) && !ancestors.contains(&resolved))
                    .then(|| (resolved, member_name.to_string()));
            }
            let Expression::Identifier(id) = obj else {
                return None;
            };
            let import = imports.get(id.name.as_str())?;
            if import.imported != "default" && import.imported != "*" {
                return None;
            }
            (import.source.as_str(), member_name)
        }
        _ => {
            let source = literal_require_source(unwrapped)?;
            let resolved = resolver.resolve(&source, from_path)?;
            return (!is_node_modules_path(&resolved) && !ancestors.contains(&resolved))
                .then(|| (resolved, "default".to_string()));
        }
    };
    let resolved = resolver.resolve(source, from_path)?;
    (!is_node_modules_path(&resolved) && !ancestors.contains(&resolved))
        .then(|| (resolved, imported.to_string()))
}

pub(super) fn literal_require_source(expr: &Expression<'_>) -> Option<String> {
    let Expression::CallExpression(call) = unwrap_ts_wrappers(expr) else {
        return None;
    };
    let Expression::Identifier(callee) = unwrap_ts_wrappers(&call.callee) else {
        return None;
    };
    if callee.name != "require" || call.arguments.len() != 1 {
        return None;
    }
    shared::optional_string(call.arguments.first()?.as_expression()?, "")
}

use super::literals::prop_key_name;
use crate::facts::DynamoOpKind;
use no_mistakes_ts_facts::ast::js_literal;
use oxc_ast::ast::{
    BindingPattern, Expression, ImportDeclarationSpecifier, ModuleExportName, Program, Statement,
};
use rustc_hash::{FxHashMap, FxHashSet};

const SDK_MODULES: &[&str] = &["@aws-sdk/client-dynamodb", "@aws-sdk/lib-dynamodb"];

/// AWS SDK v3 bindings and local import candidates.
#[derive(Debug, Default)]
pub struct TsDynamoImports {
    pub(super) local_factories: FxHashMap<String, (String, String)>,
    pub(super) metadata_commands: FxHashSet<String>,
    pub(super) possible_commands: FxHashSet<String>,
    pub has_sdk_import: bool,
    pub command_aliases: FxHashMap<String, DynamoOpKind>,
    pub sdk_command_bindings: FxHashSet<u32>,
    pub paginator_aliases: FxHashMap<String, DynamoOpKind>,
    pub sdk_paginator_bindings: FxHashSet<u32>,
    pub client_classes: FxHashSet<String>,
    pub sdk_client_bindings: FxHashSet<u32>,
    pub namespaces: FxHashSet<String>,
    pub sdk_namespace_bindings: FxHashSet<u32>,
    pub custom_wrappers: FxHashSet<String>,
}

impl TsDynamoImports {
    pub fn collect(
        program: &Program<'_>,
        custom_wrappers: &[String],
        bindings: &FxHashMap<u32, u32>,
    ) -> Self {
        let mut out = Self::default();
        out.custom_wrappers.extend(custom_wrappers.iter().cloned());
        for stmt in &program.body {
            if let Statement::ImportDeclaration(decl) = stmt {
                let Some(source) = decl.source.value.as_str() else {
                    continue;
                };
                if !SDK_MODULES.contains(&source) {
                    out.collect_candidates(decl);
                    continue;
                }
                out.has_sdk_import = true;
                for spec in decl.specifiers.iter().flatten() {
                    match spec {
                        ImportDeclarationSpecifier::ImportSpecifier(named) => {
                            let imported = match &named.imported {
                                ModuleExportName::IdentifierName(id) => id.name.as_str().to_owned(),
                                ModuleExportName::IdentifierReference(id) => {
                                    id.name.as_str().to_owned()
                                }
                                ModuleExportName::StringLiteral(s) => js_literal(s).into_owned(),
                            };
                            let span = canonical_span(bindings, named.local.span.start);
                            register_sdk_symbol(
                                &mut out,
                                &imported,
                                named.local.name.to_string(),
                                span,
                            );
                        }
                        ImportDeclarationSpecifier::ImportNamespaceSpecifier(ns) => {
                            out.namespaces.insert(ns.local.name.as_str().to_owned());
                            out.sdk_namespace_bindings
                                .insert(canonical_span(bindings, ns.local.span.start));
                        }
                        ImportDeclarationSpecifier::ImportDefaultSpecifier(_) => {}
                    }
                }
            } else if let Statement::VariableDeclaration(var) = stmt {
                collect_cjs_require(var, &mut out, bindings);
            }
        }
        out
    }

    pub fn resolve_command_name(&self, name: &str) -> Option<DynamoOpKind> {
        self.command_aliases.get(name).copied()
    }
    pub fn resolve_paginator_name(&self, name: &str) -> Option<DynamoOpKind> {
        self.paginator_aliases.get(name).copied()
    }
}
fn canonical_span(bindings: &FxHashMap<u32, u32>, start: u32) -> u32 {
    bindings.get(&start).copied().unwrap_or(start)
}
fn register_sdk_symbol(out: &mut TsDynamoImports, imported: &str, local: String, span: u32) {
    if let Some(op) = map_command_symbol(imported) {
        out.command_aliases.insert(local, op);
        out.sdk_command_bindings.insert(span);
    } else if let Some(op) = map_paginator_symbol(imported) {
        out.paginator_aliases.insert(local, op);
        out.sdk_paginator_bindings.insert(span);
    } else if super::metadata::is_non_item(imported) {
        out.metadata_commands.insert(local);
    } else if is_client_symbol(imported) {
        out.client_classes.insert(local);
        out.sdk_client_bindings.insert(span);
    }
}

fn collect_cjs_require(
    var: &oxc_ast::ast::VariableDeclaration<'_>,
    out: &mut TsDynamoImports,
    bindings: &FxHashMap<u32, u32>,
) {
    for decl in &var.declarations {
        let Some(init) = decl.init.as_ref().and_then(unwrap_cjs_require_source) else {
            continue;
        };
        if !SDK_MODULES.contains(&init.as_str()) {
            continue;
        }
        out.has_sdk_import = true;
        match &decl.id {
            BindingPattern::ObjectPattern(obj) => {
                for prop in &obj.properties {
                    let Some(imported) = prop_key_name(&prop.key) else {
                        continue;
                    };
                    if let BindingPattern::BindingIdentifier(local) = &prop.value {
                        let span = canonical_span(bindings, local.span.start);
                        register_sdk_symbol(out, &imported, local.name.to_string(), span);
                    }
                }
            }
            BindingPattern::BindingIdentifier(id) => {
                out.namespaces.insert(id.name.as_str().to_owned());
                out.sdk_namespace_bindings
                    .insert(canonical_span(bindings, id.span.start));
            }
            _ => {}
        }
    }
}

fn unwrap_cjs_require_source(mut expr: &Expression<'_>) -> Option<String> {
    for _ in 0..8 {
        match expr {
            Expression::ParenthesizedExpression(p) => expr = &p.expression,
            Expression::TSAsExpression(a) => expr = &a.expression,
            Expression::TSSatisfiesExpression(s) => expr = &s.expression,
            Expression::TSNonNullExpression(n) => expr = &n.expression,
            _ => break,
        }
    }
    let Expression::CallExpression(call) = expr else {
        return None;
    };
    let Expression::Identifier(callee) = &call.callee else {
        return None;
    };
    if callee.name != "require" || call.arguments.len() != 1 {
        return None;
    }
    let mut arg = call.arguments.first()?.as_expression()?;
    for _ in 0..8 {
        match arg {
            Expression::ParenthesizedExpression(p) => arg = &p.expression,
            Expression::TSAsExpression(a) => arg = &a.expression,
            _ => break,
        }
    }
    match arg {
        Expression::StringLiteral(s) => Some(js_literal(s).into_owned()),
        _ => None,
    }
}

include!("imports_symbols.rs");

use super::literals::prop_key_name;
use crate::facts::DynamoOpKind;
use no_mistakes_ts_facts::ast::js_literal;
use oxc_ast::ast::{BindingPattern, Expression, ImportDeclarationSpecifier, Program, Statement};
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
    pub paginator_aliases: FxHashMap<String, DynamoOpKind>,
    pub client_classes: FxHashSet<String>,
    pub namespaces: FxHashSet<String>,
    pub custom_wrappers: FxHashSet<String>,
}

impl TsDynamoImports {
    pub fn collect(program: &Program<'_>, custom_wrappers: &[String]) -> Self {
        let mut out = Self::default();
        for w in custom_wrappers {
            out.custom_wrappers.insert(w.clone());
        }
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
                                oxc_ast::ast::ModuleExportName::IdentifierName(id) => {
                                    id.name.as_str().to_owned()
                                }
                                oxc_ast::ast::ModuleExportName::IdentifierReference(id) => {
                                    id.name.as_str().to_owned()
                                }
                                oxc_ast::ast::ModuleExportName::StringLiteral(s) => {
                                    js_literal(s).into_owned()
                                }
                            };
                            let local = named.local.name.as_str().to_owned();
                            register_sdk_symbol(&mut out, &imported, local);
                        }
                        ImportDeclarationSpecifier::ImportNamespaceSpecifier(ns) => {
                            out.namespaces.insert(ns.local.name.as_str().to_owned());
                        }
                        ImportDeclarationSpecifier::ImportDefaultSpecifier(_) => {}
                    }
                }
            } else if let Statement::VariableDeclaration(var) = stmt {
                collect_cjs_require(var, &mut out);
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

fn register_sdk_symbol(out: &mut TsDynamoImports, imported: &str, local: String) {
    if let Some(op) = map_command_symbol(imported) {
        out.command_aliases.insert(local, op);
    } else if let Some(op) = map_paginator_symbol(imported) {
        out.paginator_aliases.insert(local, op);
    } else if super::metadata::is_non_item(imported) {
        out.metadata_commands.insert(local);
    } else if is_client_symbol(imported) {
        out.client_classes.insert(local);
    }
}

fn collect_cjs_require(var: &oxc_ast::ast::VariableDeclaration<'_>, out: &mut TsDynamoImports) {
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
                        register_sdk_symbol(out, &imported, local.name.as_str().to_owned());
                    }
                }
            }
            BindingPattern::BindingIdentifier(id) => {
                out.namespaces.insert(id.name.as_str().to_owned());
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

pub fn map_command_symbol(name: &str) -> Option<DynamoOpKind> {
    match name {
        "ScanCommand" => Some(DynamoOpKind::Scan),
        "QueryCommand" => Some(DynamoOpKind::Query),
        "GetItemCommand" | "GetCommand" => Some(DynamoOpKind::GetItem),
        "PutItemCommand" | "PutCommand" => Some(DynamoOpKind::PutItem),
        "UpdateItemCommand" | "UpdateCommand" => Some(DynamoOpKind::UpdateItem),
        "DeleteItemCommand" | "DeleteCommand" => Some(DynamoOpKind::DeleteItem),
        "BatchGetItemCommand" | "BatchGetCommand" => Some(DynamoOpKind::BatchGetItem),
        "BatchWriteItemCommand" | "BatchWriteCommand" => Some(DynamoOpKind::BatchWriteItem),
        "TransactWriteItemsCommand" | "TransactWriteCommand" => {
            Some(DynamoOpKind::TransactWriteItems)
        }
        "TransactGetItemsCommand" | "TransactGetCommand" => Some(DynamoOpKind::TransactGetItems),
        _ => None,
    }
}

pub fn map_paginator_symbol(name: &str) -> Option<DynamoOpKind> {
    match name {
        "paginateQuery" => Some(DynamoOpKind::PaginateQuery),
        "paginateScan" => Some(DynamoOpKind::PaginateScan),
        _ => None,
    }
}

pub fn map_client_method(name: &str) -> Option<DynamoOpKind> {
    match name {
        "scan" => Some(DynamoOpKind::Scan),
        "query" => Some(DynamoOpKind::Query),
        "getItem" | "get" => Some(DynamoOpKind::GetItem),
        "putItem" | "put" => Some(DynamoOpKind::PutItem),
        "updateItem" | "update" => Some(DynamoOpKind::UpdateItem),
        "deleteItem" | "delete" => Some(DynamoOpKind::DeleteItem),
        "batchGetItem" | "batchGet" => Some(DynamoOpKind::BatchGetItem),
        "batchWriteItem" | "batchWrite" => Some(DynamoOpKind::BatchWriteItem),
        "transactWriteItems" | "transactWrite" => Some(DynamoOpKind::TransactWriteItems),
        "transactGetItems" | "transactGet" => Some(DynamoOpKind::TransactGetItems),
        _ => None,
    }
}

pub fn is_client_symbol(name: &str) -> bool {
    matches!(
        name,
        "DynamoDBClient" | "DynamoDBDocumentClient" | "DynamoDB" | "DynamoDBDocument"
    )
}

use crate::facts::DynamoOpKind;
use no_mistakes_ts_facts::ast::js_literal;
use oxc_ast::ast::{ImportDeclarationSpecifier, Program, Statement};
use rustc_hash::{FxHashMap, FxHashSet};

const SDK_MODULES: &[&str] = &["@aws-sdk/client-dynamodb", "@aws-sdk/lib-dynamodb"];

/// Resolved AWS SDK v3 DynamoDB imports and client bindings for one TS/JS file.
#[derive(Debug, Default)]
pub struct TsDynamoImports {
    pub has_sdk_import: bool,
    pub command_aliases: FxHashMap<String, DynamoOpKind>,
    pub paginator_aliases: FxHashMap<String, DynamoOpKind>,
    pub client_classes: FxHashSet<String>,
    pub namespaces: FxHashSet<String>,
    pub client_vars: FxHashSet<String>,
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
                    continue;
                }
                out.has_sdk_import = true;
                let Some(specifiers) = &decl.specifiers else {
                    continue;
                };
                for spec in specifiers {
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
            }
        }
        out
    }

    pub fn resolve_command_name(&self, name: &str) -> Option<DynamoOpKind> {
        self.command_aliases
            .get(name)
            .copied()
            .or_else(|| map_command_symbol(name))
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
    } else if is_client_symbol(imported) {
        out.client_classes.insert(local);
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

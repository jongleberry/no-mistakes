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

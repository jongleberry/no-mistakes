// Attributes of a `PutItem` that some paths add. Table `receipts` needs `tenantId`,
// and a literal one has to start with `TENANT#`.
use aws_sdk_dynamodb::types::AttributeValue;
use aws_sdk_dynamodb::Client;
use std::collections::HashMap;

pub async fn clean_optional_then_item(client: &Client, tenant: AttributeValue, id: AttributeValue, note: Option<AttributeValue>) {
    let put = client.put_item().table_name("receipts").item("tenantId", tenant);
    let put = match note {
        Some(note) => put.item("note", note),
        None => put,
    };
    let _ = put.item("id", id).send().await;
}

pub async fn clean_optional_last(client: &Client, tenant: AttributeValue, id: AttributeValue, note: Option<AttributeValue>) {
    let put = client.put_item().table_name("receipts").item("tenantId", tenant).item("id", id);
    let put = if let Some(note) = note { put.item("note", note) } else { put };
    let _ = put.send().await;
}

pub async fn clean_optional_in_statement(client: &Client, tenant: AttributeValue, id: AttributeValue, note: Option<AttributeValue>) {
    let mut put = client.put_item().table_name("receipts").item("tenantId", tenant);
    if let Some(note) = note {
        put = put.item("note", note);
    }
    let _ = put.item("id", id).send().await;
}

pub async fn tenant_on_no_path(client: &Client, id: AttributeValue, note: Option<AttributeValue>) {
    let put = client.put_item().table_name("receipts").item("id", id);
    let put = match note {
        Some(note) => put.item("note", note),
        None => put,
    };
    let _ = put.send().await;
}

pub async fn tenant_on_one_path(client: &Client, id: AttributeValue, tenant: Option<AttributeValue>) {
    let put = client.put_item().table_name("receipts").item("id", id);
    let put = match tenant {
        Some(tenant) => put.item("tenantId", tenant),
        None => put,
    };
    let _ = put.send().await;
}

pub async fn wrong_prefix_on_first_path(client: &Client, id: AttributeValue, own: bool) {
    let put = client.put_item().table_name("receipts").item("id", id);
    let put = if own {
        put.item("tenantId", AttributeValue::S("first".to_string()))
    } else {
        put.item("tenantId", AttributeValue::S("TENANT#1".to_string()))
    };
    let _ = put.send().await;
}

pub async fn wrong_prefix_on_second_path(client: &Client, id: AttributeValue, own: bool) {
    let put = client.put_item().table_name("receipts").item("id", id);
    let put = if own {
        put.item("tenantId", AttributeValue::S("TENANT#1".to_string()))
    } else {
        put.item("tenantId", AttributeValue::S("second".to_string()))
    };
    let _ = put.send().await;
}

pub async fn wrong_prefix_beside_variable(client: &Client, tenant: AttributeValue, own: bool) {
    let put = client.put_item().table_name("receipts");
    let put = if own {
        put.item("tenantId", tenant)
    } else {
        put.item("tenantId", AttributeValue::S("third".to_string()))
    };
    let _ = put.send().await;
}

pub async fn clean_prefix_on_both_paths(client: &Client, own: bool) {
    let put = client.put_item().table_name("receipts");
    let put = if own {
        put.item("tenantId", AttributeValue::S("TENANT#1".to_string()))
    } else {
        put.item("tenantId", AttributeValue::S("TENANT#2".to_string()))
    };
    let _ = put.send().await;
}

pub async fn clean_wrong_prefix_replaced(client: &Client, tenant: AttributeValue, own: bool) {
    let put = client.put_item().table_name("receipts");
    let put = if own {
        put.item("tenantId", AttributeValue::S("draft".to_string()))
    } else {
        put.item("tenantId", AttributeValue::S("TENANT#1".to_string()))
    };
    let _ = put.item("tenantId", tenant).send().await;
}

pub async fn unresolved_map_on_one_path(client: &Client, all: Option<HashMap<String, AttributeValue>>, id: AttributeValue) {
    let put = client.put_item().table_name("receipts");
    let put = match all {
        Some(all) => put.set_item(Some(all)),
        None => put,
    };
    let _ = put.item("id", id).send().await;
}

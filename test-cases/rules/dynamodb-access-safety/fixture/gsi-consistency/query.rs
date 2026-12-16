use aws_sdk_dynamodb::{types::AttributeValue, Client};

pub async fn reads(client: &Client, flag: bool, optional: Option<bool>) {
    client
        .query()
        .table_name("orders")
        .index_name("by-customer")
        .key_condition_expression("customerId = :customer")
        .expression_attribute_values(":customer", AttributeValue::S("customer-1".into()))
        .consistent_read(flag)
        .send()
        .await;
    client
        .query()
        .table_name("orders")
        .index_name("by-customer")
        .key_condition_expression("customerId = :customer")
        .expression_attribute_values(":customer", AttributeValue::S("customer-1".into()))
        .set_consistent_read(optional)
        .send()
        .await;
    client
        .query()
        .table_name("orders")
        .index_name("by-customer")
        .key_condition_expression("customerId = :customer")
        .expression_attribute_values(":customer", AttributeValue::S("customer-1".into()))
        .consistent_read(true)
        .send()
        .await;
    client
        .query()
        .table_name("orders")
        .index_name("by-customer")
        .key_condition_expression("customerId = :customer")
        .expression_attribute_values(":customer", AttributeValue::S("customer-1".into()))
        .consistent_read(false)
        .send()
        .await;
    client
        .query()
        .table_name("orders")
        .index_name("by-customer")
        .key_condition_expression("customerId = :customer")
        .expression_attribute_values(":customer", AttributeValue::S("customer-1".into()))
        .consistent_read(true)
        .set_consistent_read(None)
        .send()
        .await;
    client
        .query()
        .table_name("orders")
        .index_name("by-customer")
        .key_condition_expression("customerId = :customer")
        .expression_attribute_values(":customer", AttributeValue::S("customer-1".into()))
        .send()
        .await;
}

pub async fn joined(client: &Client, branch: bool) {
    let mut query = client
        .query()
        .table_name("orders")
        .index_name("by-customer")
        .key_condition_expression("customerId = :customer")
        .expression_attribute_values(":customer", AttributeValue::S("customer-1".into()));
    if branch {
        query = query.consistent_read(true);
    }
    query.send().await;
}

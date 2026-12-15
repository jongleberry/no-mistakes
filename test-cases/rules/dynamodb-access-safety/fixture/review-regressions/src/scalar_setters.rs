pub async fn optional_query_fields(client: &aws_sdk_dynamodb::Client, name: &str) {
    let _ = client
        .query()
        .table_name("orders")
        .set_index_name(Some("by-customer".into()))
        .set_key_condition_expression(Some("customerId = :c".into()))
        .set_filter_expression(Some("active = :a".into()))
        .consistent_read(true)
        .set_consistent_read(None)
        .set_limit(Some(3))
        .send()
        .await;

    let _ = client
        .query()
        .table_name("orders")
        .index_name("by-customer")
        .set_index_name(Some(name.into()))
        .expression_attribute_names("#pk", "pk")
        .expression_attribute_names("#pk", name)
        .expression_attribute_names(name, "sk")
        .set_expression_attribute_names(None)
        .send()
        .await;
}

pub async fn rust_bad_scan(client: &aws_sdk_dynamodb::Client) {
    let _ = client.scan().table_name("orders").send().await;
}

pub async fn rust_unbounded_paginator(client: &aws_sdk_dynamodb::Client) {
    let _ = client
        .query()
        .table_name("orders")
        .key_condition_expression("pk = :pk")
        .into_paginator()
        .send()
        .collect::<Vec<_>>()
        .await;
}

pub async fn rust_gsi_strong_read_and_bad_index(client: &aws_sdk_dynamodb::Client) {
    let _ = client
        .query()
        .table_name("orders")
        .index_name("by-customer")
        .consistent_read(true)
        .key_condition_expression("customerId = :c")
        .send()
        .await;

    let _ = client
        .query()
        .table_name("orders")
        .index_name("nonexistent-idx")
        .key_condition_expression("pk = :v")
        .send()
        .await;

    let _ = client
        .query()
        .table_name("orders")
        .key_condition_expression("bad = :v")
        .limit(1)
        .send()
        .await;
}

pub async fn rust_dropped_token_and_filter(client: &aws_sdk_dynamodb::Client) {
    let res = client
        .query()
        .table_name("orders")
        .key_condition_expression("pk = :pk")
        .filter_expression("total > :t")
        .send()
        .await
        .unwrap();
    let _filtered: Vec<_> = res.items().iter().filter(|_| true).collect();
}

pub async fn rust_per_row_and_policies(client: &aws_sdk_dynamodb::Client, ids: &[&str]) {
    for id in ids {
        let _ = client
            .get_item()
            .table_name("orders")
            .key("pk", AttributeValue::S(id.to_string()))
            .send()
            .await;
    }

    let _ = client
        .put_item()
        .table_name("orders")
        .item("pk", AttributeValue::S("GLOBAL".to_string()))
        .item("sk", AttributeValue::S("1".to_string()))
        .send()
        .await;

    let _ = client
        .put_item()
        .table_name("sessions")
        .item("pk", AttributeValue::S("S1".to_string()))
        .send()
        .await;
}

pub async fn rust_batch_discard_and_tx_dup(client: &aws_sdk_dynamodb::Client) {
    let _ = client
        .batch_write_item()
        .request_items("orders", vec![w1, w2])
        .send()
        .await;

    let _ = client
        .transact_write_items()
        .transact_items(
            TransactWriteItem::builder()
                .put(
                    Put::builder()
                        .table_name("orders")
                        .item("pk", AttributeValue::S("ORD#1".into()))
                        .item("tenantId", AttributeValue::S("TENANT#1".into()))
                        .build(),
                )
                .build(),
        )
        .transact_items(
            TransactWriteItem::builder()
                .update(
                    Update::builder()
                        .table_name("orders")
                        .key("pk", AttributeValue::S("ORD#1".into()))
                        .key("tenantId", AttributeValue::S("TENANT#1".into()))
                        .build(),
                )
                .build(),
        )
        .send()
        .await;
}

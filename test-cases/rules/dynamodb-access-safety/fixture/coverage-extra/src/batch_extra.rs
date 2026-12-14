pub async fn rust_extra_coverage(client: &aws_sdk_dynamodb::Client, dyn_tbl: &str) {
    let _ = client
        .query()
        .table_name("orders")
        .key_condition_expression("#pk = :pk AND begins_with(#sk, :p)")
        .expression_attribute_names("#pk", "pk")
        .expression_attribute_names("#sk", "sk")
        .into_paginator()
        .send()
        .take(2);

    let _ = client
        .batch_get_item()
        .request_items("orders", KeysAndAttributes::builder().keys(k1).keys(k2).build())
        .send()
        .await;

    let _ = client
        .batch_get_item()
        .request_items("orders", KeysAndAttributes::builder().set_keys(Some(vec![k1, k2])).build())
        .send()
        .await;

    let _ = client
        .transact_write_items()
        .set_transact_items(Some(vec![
            TransactWriteItem::builder()
                .delete(Delete::builder().table_name("orders").key("pk", AttributeValue::S("D1".into())).build())
                .build(),
            TransactWriteItem::builder()
                .condition_check(ConditionCheck::builder().table_name("orders").key("pk", AttributeValue::S("D1".into())).build())
                .build(),
        ]))
        .send()
        .await;

    let _ = client.update_item().table_name("orders").set_key(None).send().await;
    let _ = client.delete_item().table_name("orders").key("pk", AttributeValue::S("DEL".into())).send().await;
    let _ = client.transact_get_items().transact_items(TransactGetItem::builder().get(Get::builder().table_name(dyn_tbl).build()).build()).send().await;
    let _ = client.put_item().table_name(dyn_tbl).set_item(None).set_request_items(None).send().await;
}

pub async fn rust_named_paginator_unbounded(client: &aws_sdk_dynamodb::Client) {
    let paginator = client
        .query()
        .table_name("orders")
        .key_condition_expression("pk = :pk")
        .into_paginator();
    let _pages = paginator.send().collect::<Vec<_>>().await;
}

pub async fn rust_direct_batch_return(
    client: &aws_sdk_dynamodb::Client,
) -> Result<aws_sdk_dynamodb::operation::batch_write_item::BatchWriteItemOutput, ()> {
    Ok(client
        .batch_write_item()
        .request_items("orders", vec![])
        .send()
        .await
        .map_err(|_| ())?)
}

pub async fn rust_paginator_builder_shadowed_by_plain_query(client: &aws_sdk_dynamodb::Client) {
    let req = client
        .query()
        .table_name("orders")
        .key_condition_expression("pk = :pk")
        .into_paginator();
    let req = client
        .query()
        .table_name("orders")
        .key_condition_expression("pk = :pk")
        .limit(1);
    let _ = req.send().await;
}

pub async fn rust_other_fn_reuses_builder_name(client: &aws_sdk_dynamodb::Client) {
    let req = client
        .query()
        .table_name("orders")
        .key_condition_expression("pk = :pk")
        .limit(1);
    let _ = req.send().await;
}

pub async fn rust_scan_builder_rebound_setter(client: &aws_sdk_dynamodb::Client) {
    let req = client.scan().table_name("orders");
    let req = req.limit(10);
    let _ = req.send().await;
}

pub async fn rust_split_item_setters_preserve_ttl_and_tenant(client: &aws_sdk_dynamodb::Client) {
    let put_session = client
        .put_item()
        .table_name("sessions")
        .item("expiresAt", AttributeValue::S("999".to_owned()));
    let put_session = put_session.item("pk", AttributeValue::S("S1".to_owned()));
    let _ = put_session.send().await;

    let put_order = client
        .put_item()
        .table_name("orders")
        .item("tenantId", AttributeValue::S("TENANT#1".to_owned()));
    let put_order = put_order.item("pk", AttributeValue::S("ORD#1".to_owned()));
    let _ = put_order.send().await;
}

pub async fn rust_batch_same_table_replace(client: &aws_sdk_dynamodb::Client) -> Result<(), ()> {
    let same_tbl = client.batch_write_item().request_items("orders", vec![w1, w2]);
    let same_tbl = same_tbl.request_items("orders", vec![w3]);
    let res = same_tbl.send().await.map_err(|_| ())?;
    Ok(res).map(|_| ())
}

pub async fn rust_batch_distinct_tables_and_tx_order(
    client: &aws_sdk_dynamodb::Client,
) -> Result<(), ()> {
    let two_tbls = client.batch_write_item().request_items("orders", vec![w1, w2]);
    let two_tbls = two_tbls.request_items("sessions", vec![w3]);
    let res = two_tbls.send().await.map_err(|_| ())?;

    let _ = client
        .transact_write_items()
        .transact_items(tx1)
        .set_transact_items(Some(vec![tx2]))
        .send()
        .await;

    let _ = client
        .transact_write_items()
        .set_transact_items(Some(vec![tx2]))
        .transact_items(tx1)
        .send()
        .await;
    Ok(res).map(|_| ())
}

pub async fn rust_mixed_batch_preserves_min_size(
    client: &aws_sdk_dynamodb::Client,
    pending: Vec<WriteRequest>,
) -> Result<(), ()> {
    let res = client
        .batch_write_item()
        .request_items("orders", vec![w1, w2, w3])
        .request_items("sessions", pending)
        .send()
        .await
        .map_err(|_| ())?;
    Ok(res).map(|_| ())
}

pub async fn rust_replaced_batch_clears_prior_min(
    client: &aws_sdk_dynamodb::Client,
    pending: Vec<WriteRequest>,
) -> Result<(), ()> {
    let res = client
        .batch_write_item()
        .request_items("orders", vec![w1, w2, w3])
        .request_items("orders", pending)
        .send()
        .await
        .map_err(|_| ())?;
    Ok(res).map(|_| ())
}

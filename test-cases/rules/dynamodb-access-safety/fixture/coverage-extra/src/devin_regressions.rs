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

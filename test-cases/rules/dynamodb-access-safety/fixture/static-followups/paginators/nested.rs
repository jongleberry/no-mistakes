pub async fn pages(client: &aws_sdk_dynamodb::Client) {
    let _ = client
        .query()
        .table_name("orders")
        .limit(client.scan().table_name("orders").send().await.unwrap().count())
        .into_paginator()
        .send()
        .collect::<Vec<_>>()
        .await;
    client.scan().table_name("orders").send().await;
}

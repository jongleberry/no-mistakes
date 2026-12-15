async fn pages(client: &aws_sdk_dynamodb::Client, data: &[u8]) {
    let _ = &data[0..2];
    let _ = client.query().table_name("other").into_paginator().send().collect().await;
}

async fn separate(client: &aws_sdk_dynamodb::Client) {
    let first = client.query().table_name("other").send().await.unwrap();
    consume(first.last_evaluated_key());
    let second = client.query().table_name("other").send().await.unwrap();
    consume(second.items());
}

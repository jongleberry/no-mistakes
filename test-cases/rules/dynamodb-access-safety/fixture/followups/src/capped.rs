async fn limited(client: &aws_sdk_dynamodb::Client) {
    let pages = client.query().table_name("other").into_paginator().send().take(2);
    consume(pages);
    let pages = client.scan().table_name("other").into_paginator().send().take(3).collect().await;
    consume(pages);
}

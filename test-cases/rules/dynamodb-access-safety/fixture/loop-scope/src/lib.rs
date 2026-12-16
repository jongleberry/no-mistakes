async fn pages(client: &aws_sdk_dynamodb::Client, data: &[u8], n: usize) {
    consume(&data[0..n]);
    let _ = client.query().table_name("orders").key_condition_expression("pk = :pk").into_paginator().send().collect::<Vec<_>>().await;
}

async fn queries(client: &aws_sdk_dynamodb::Client) {
    let first = client.query().table_name("orders").key_condition_expression("pk = :pk").send().await.unwrap();
    consume(first.items(), first.last_evaluated_key());
    let second = client.query().table_name("orders").key_condition_expression("pk = :pk").send().await.unwrap();
    consume(second.items());
}

async fn batches(client: &aws_sdk_dynamodb::Client, mut queue: Queue) {
    while queue.is_some() {
        let reply = client.batch_write_item().set_request_items(queue).send().await.unwrap();
        queue = reply.unprocessed_items().cloned();
        for _ in 0..3 { consume(1); }
    }
    for _ in 0..3 {
        let reply = client.batch_write_item().set_request_items(queue).send().await.unwrap();
        queue = reply.unprocessed_items().cloned();
        tokio::time::sleep(duration()).await;
    }
}

async fn bounded(client: &aws_sdk_dynamodb::Client, mut queue: Queue) {
    let mut attempts = 0;
    while queue.is_some() && attempts < 5 {
        let reply = client.batch_write_item().set_request_items(queue).send().await.unwrap();
        queue = reply.unprocessed_items().cloned();
        attempts += 1;
        if attempts >= 3 { break; }
        tokio::time::sleep(duration()).await;
    }
    let _ = client.query().table_name("orders").key_condition_expression("pk = :pk").into_paginator().send().take(3).collect::<Vec<_>>().await;
}

async fn separate_batches(client: &aws_sdk_dynamodb::Client, a: Queue, b: Queue) {
    let first = client.batch_write_item().set_request_items(a).send().await.unwrap();
    consume(first.unprocessed_items());
    let _ = client.batch_write_item().set_request_items(b).send().await.unwrap();
}

async fn nested(client: &aws_sdk_dynamodb::Client, mut cursor: Cursor, original: Queue) {
    for _ in 0..3 {
        let _ = client.query().table_name("orders").key_condition_expression("pk = :pk").into_paginator().send().collect::<Vec<_>>().await;
        let _ = client.query().table_name("orders").key_condition_expression("pk = :pk").into_paginator().send().take(2).collect::<Vec<_>>().await;
    }
    while cursor.is_some() {
        let builder = client.query().table_name("orders").key_condition_expression("pk = :pk").set_exclusive_start_key(cursor);
        let page = builder.send().await.unwrap();
        cursor = page.last_evaluated_key().cloned();
    }
    loop {
        let reply = client.batch_write_item().set_request_items(original.clone()).send().await.unwrap();
        consume(reply.unprocessed_items());
    }
}

async fn independent(client: &aws_sdk_dynamodb::Client, table: &str, mut pending: Writes, batches: Vec<Queue>, keys: Vec<Key>) {
    while !pending.is_empty() {
        let reply = client.batch_write_item().request_items(table, pending.clone()).send().await.unwrap();
        pending = from_table(reply.unprocessed_items(), table);
    }
    for batch in batches {
        let reply = client.batch_write_item().set_request_items(batch).send().await.unwrap();
        consume(reply.unprocessed_items());
    }
    for _ in 0..3 {
        let pages = client.query().table_name("orders").key_condition_expression("pk = :pk").into_paginator().send().take(2);
        let _ = pages.collect::<Vec<_>>().await;
    }
    for key in keys {
        let builder = client.query().table_name("orders").key_condition_expression("pk = :pk").set_exclusive_start_key(key).limit(1);
        let page = builder.send().await.unwrap();
        consume(page.items(), page.last_evaluated_key());
    }
}

async fn copies(client: &aws_sdk_dynamodb::Client, mut cursor: Cursor, mut pending: Writes) {
    while cursor.is_some() {
        let page = client.query().table_name("orders").key_condition_expression("pk = :pk").set_exclusive_start_key(cursor).send().await.unwrap();
        cursor = page.last_evaluated_key().cloned();
        checkpoint = page.last_evaluated_key().cloned();
    }
    for _ in 0..3 {
        let reply = client.batch_write_item().request_items("orders", pending.clone()).send().await.unwrap();
        let Some(remaining) = reply.unprocessed_items().and_then(|map| map.get("orders")) else { break };
        pending.clone_from(remaining);
        tokio::time::sleep(duration()).await;
    }
}

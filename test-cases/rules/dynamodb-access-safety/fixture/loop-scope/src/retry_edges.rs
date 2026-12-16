async fn retries(client: &aws_sdk_dynamodb::Client, mut queue: Queue, original: Queue, items: &[Item]) {
    for _ in 0..3 {
        let reply = client.batch_write_item().set_request_items(queue.clone()).send().await.unwrap();
        queue = reply.unprocessed_items().cloned();
        for _ in items { queue = original.clone(); }
        tokio::time::sleep(duration()).await;
    }
    for _ in 0..3 {
        let reply = client.batch_write_item().set_request_items(queue.clone()).send().await.unwrap();
        queue = reply.unprocessed_items().cloned();
        while more() { queue = original.clone(); }
        tokio::time::sleep(duration()).await;
    }
    for _ in 0..3 {
        let reply = client.batch_write_item().set_request_items(queue.clone()).send().await.unwrap();
        queue = reply.unprocessed_items().cloned();
        for _ in 0..0 { queue = original.clone(); }
        tokio::time::sleep(duration()).await;
    }
    for _ in 0..3 {
        let reply = client.batch_write_item().set_request_items(queue.clone()).send().await.unwrap();
        queue = reply.unprocessed_items().cloned();
        for _ in 0..1 { queue = original.clone(); }
        tokio::time::sleep(duration()).await;
    }
    for _ in 0..3 {
        let reply = client.batch_write_item().set_request_items(queue.clone()).send().await.unwrap();
        for _ in 0..1 { let pending = reply.unprocessed_items().cloned(); queue = pending; }
        tokio::time::sleep(duration()).await;
    }
    for _ in 0..3 {
        let reply = client.batch_write_item().set_request_items(queue.clone()).send().await.unwrap();
        for _ in 0..1 { let pending = reply.unprocessed_items().cloned(); if skip() { break; } queue = pending; }
        tokio::time::sleep(duration()).await;
    }
    for _ in 0..3 {
        let reply = client.batch_write_item().set_request_items(queue.clone()).send().await.unwrap();
        for _ in 0..1 { let pending = reply.unprocessed_items().cloned(); let pending = original.clone(); queue = pending; }
        tokio::time::sleep(duration()).await;
    }
    for _ in 0..3 {
        let reply = client.batch_write_item().set_request_items(queue.clone()).send().await.unwrap();
        for _ in items { let pending = reply.unprocessed_items().cloned(); queue = pending; }
        tokio::time::sleep(duration()).await;
    }
}

async fn pages(client: &aws_sdk_dynamodb::Client, mut cursor: Cursor) {
    'pages: while cursor.is_some() {
        let page = client.query().table_name("orders").key_condition_expression("pk = :pk").set_exclusive_start_key(cursor.clone()).limit(1).send().await.unwrap();
        cursor = page.last_evaluated_key().cloned();
        'pages: { break 'pages; }
    }
    'pages: while cursor.is_some() {
        let page = client.query().table_name("orders").key_condition_expression("pk = :pk").set_exclusive_start_key(cursor.clone()).limit(1).send().await.unwrap();
        cursor = page.last_evaluated_key().cloned();
        'block: { break 'pages; }
    }
}

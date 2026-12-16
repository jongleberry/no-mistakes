async fn send(client: &aws_sdk_dynamodb::Client, mut queue: Queue, mut cursor: Cursor) {
    let mut attempts = 0;
    'retry: while queue.is_some() {
        let reply = client.batch_write_item().set_request_items(queue).send().await.unwrap();
        queue = reply.unprocessed_items().cloned();
        attempts += 1;
        if attempts >= 3 {
            if queue.is_some() { continue 'retry; }
            break 'retry;
        }
    }
    for _ in 0..3 {
        let reply = client.batch_write_item().set_request_items(queue).send().await.unwrap();
        queue = reply.unprocessed_items().cloned();
        tokio::time::sleep(duration()).await;
        if queue.is_some() { continue; }
        queue = None;
        break;
    }
    'pages: loop {
        let page = client.query().table_name("orders").key_condition_expression("pk = :pk").set_exclusive_start_key(cursor.clone()).limit(1).send().await.unwrap();
        for row in page.items() {
            if more(row) {
                cursor = page.last_evaluated_key().cloned();
                continue 'pages;
            }
        }
        break;
    }
}

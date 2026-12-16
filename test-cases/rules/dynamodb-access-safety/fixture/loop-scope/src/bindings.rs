async fn aliases(client: &aws_sdk_dynamodb::Client) {
    let first = client.query().table_name("orders").key_condition_expression("pk = :pk").send().await.unwrap();
    consume(first.items());
    let mut page = first;
    let second = client.query().table_name("orders").key_condition_expression("pk = :pk").send().await.unwrap();
    page = second;
    consume(page.items(), page.last_evaluated_key());
}

async fn shadow(client: &aws_sdk_dynamodb::Client, pending: Queue) {
    loop {
        let reply = client.batch_write_item().set_request_items(pending.clone()).send().await.unwrap();
        if let Some(mut pending) = reply.unprocessed_items().cloned() {
            pending.retain(keep);
            consume(pending);
        }
    }
}

async fn unwrap_batch(client: &aws_sdk_dynamodb::Client, pending: Queue) {
    let reply = client.batch_write_item().set_request_items(pending).send().await;
    if let Ok(reply) = reply {
        consume(reply.unprocessed_items());
    }
}

async fn continue_pages(client: &aws_sdk_dynamodb::Client, mut cursor: Cursor) {
    loop {
        let page = client.query().table_name("orders").key_condition_expression("pk = :pk").set_exclusive_start_key(cursor).send().await.unwrap();
        cursor = page.last_evaluated_key().cloned();
        if cursor.is_some() { continue; }
        break;
    }
}

async fn first_page(client: &aws_sdk_dynamodb::Client, keys: Vec<Key>, mut cursor: Cursor) {
    for key in keys {
        let page = client.query().table_name("orders").key_condition_expression("pk = :pk").set_exclusive_start_key(cursor).limit(1).send().await.unwrap();
        if !page.items().is_empty() {
            cursor = page.last_evaluated_key().cloned();
            if cursor.is_some() { log(&cursor); }
            return (page.items(), cursor);
        }
    }
}

async fn carry(client: &aws_sdk_dynamodb::Client, mut pending: Queue, mut cursor: Cursor) {
    loop {
        let reply = client.batch_write_item().set_request_items(pending.clone()).send().await.unwrap();
        pending = reply.unprocessed_items().cloned();
        if let Some(pending) = &pending {
            if !pending.is_empty() { continue; }
        }
        break;
    }
    'pages: loop {
        let page = client.query().table_name("orders").key_condition_expression("pk = :pk").set_exclusive_start_key(cursor).send().await.unwrap();
        cursor = page.last_evaluated_key().cloned();
        for row in page.items() {
            if more(row) { continue 'pages; }
            break;
        }
        break;
    }
}

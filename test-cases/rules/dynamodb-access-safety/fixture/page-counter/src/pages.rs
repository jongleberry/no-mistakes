async fn counted(client: &aws_sdk_dynamodb::Client, mut cursor: Cursor) -> Cursor {
    let mut pages_read = 0;
    while cursor.is_some() && pages_read < 5 {
        let page = client.query().table_name("orders").key_condition_expression("pk = :pk").set_exclusive_start_key(cursor).send().await.unwrap();
        cursor = page.last_evaluated_key().cloned();
        pages_read += 1;
    }
    cursor
}

async fn stopped(client: &aws_sdk_dynamodb::Client, mut cursor: Cursor) -> Cursor {
    let mut requests = 0;
    while cursor.is_some() {
        let page = client.query().table_name("orders").key_condition_expression("pk = :pk").set_exclusive_start_key(cursor).send().await.unwrap();
        cursor = page.last_evaluated_key().cloned();
        requests += 1;
        if requests >= 5 { break; }
    }
    cursor
}

async fn never_grows(client: &aws_sdk_dynamodb::Client, mut cursor: Cursor) -> Cursor {
    let pages_read = 0;
    while cursor.is_some() && pages_read < 5 {
        let page = client.query().table_name("orders").key_condition_expression("pk = :pk").set_exclusive_start_key(cursor).send().await.unwrap();
        cursor = page.last_evaluated_key().cloned();
    }
    cursor
}

async fn reset(client: &aws_sdk_dynamodb::Client, mut cursor: Cursor) -> Cursor {
    let mut pages_read = 0;
    while cursor.is_some() && pages_read < 5 {
        let page = client.query().table_name("orders").key_condition_expression("pk = :pk").set_exclusive_start_key(cursor).send().await.unwrap();
        cursor = page.last_evaluated_key().cloned();
        pages_read += 1;
        if page.items().is_empty() { pages_read = 0; }
    }
    cursor
}

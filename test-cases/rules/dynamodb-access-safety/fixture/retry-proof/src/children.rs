async fn pages(client: &aws_sdk_dynamodb::Client, mut cursor: Cursor, original: Cursor) {
    while cursor.is_some() {
        let page = client.query().table_name("orders").key_condition_expression("pk = :pk").set_exclusive_start_key(cursor.clone()).limit(1).send().await.unwrap();
        for _ in 0..1 { cursor = page.last_evaluated_key().cloned(); }
    }
    while cursor.is_some() {
        let page = client.query().table_name("orders").key_condition_expression("pk = :pk").set_exclusive_start_key(cursor.clone()).limit(1).send().await.unwrap();
        for _ in 0..0 { cursor = page.last_evaluated_key().cloned(); }
    }
    while cursor.is_some() {
        let page = client.query().table_name("orders").key_condition_expression("pk = :pk").set_exclusive_start_key(cursor.clone()).limit(1).send().await.unwrap();
        for _ in 0..=0 { cursor = page.last_evaluated_key().cloned(); return; }
    }
    while cursor.is_some() {
        let page = client.query().table_name("orders").key_condition_expression("pk = :pk").set_exclusive_start_key(cursor.clone()).limit(1).send().await.unwrap();
        for _ in [0] { cursor = page.last_evaluated_key().cloned(); cursor = original.clone(); }
    }
}

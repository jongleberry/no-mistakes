async fn blocks(client: &aws_sdk_dynamodb::Client, mut cursor: Cursor) {
    while cursor.is_some() {
        let page = client.query().table_name("orders").key_condition_expression("pk = :pk").set_exclusive_start_key(cursor.clone()).limit(1).send().await.unwrap();
        cursor = page.last_evaluated_key().cloned();
        'done: { break 'done; }
    }
    'pages: while cursor.is_some() {
        let page = client.query().table_name("orders").key_condition_expression("pk = :pk").set_exclusive_start_key(cursor.clone()).limit(1).send().await.unwrap();
        cursor = page.last_evaluated_key().cloned();
        'done: { break 'pages; }
    }
}

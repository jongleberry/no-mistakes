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

async fn send(client: &aws_sdk_dynamodb::Client, mut queue: Queue, original: Queue) {
    for _ in 0..3 {
        let reply = client.batch_write_item().set_request_items(queue).send().await.unwrap();
        queue = reply.unprocessed_items().cloned();
        tokio::time::sleep(duration()).await;
        if use_subset() { continue; }
        queue = original.clone();
    }
    let mut attempts = 0;
    while queue.is_some() {
        let reply = client.batch_write_item().set_request_items(queue).send().await.unwrap();
        queue = reply.unprocessed_items().cloned();
        tokio::time::sleep(duration()).await;
        attempts += 1;
        if attempts >= 3 { break; } else { continue; }
    }
}

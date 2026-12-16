async fn retry(client: &aws_sdk_dynamodb::Client, mut queue: Queue, original: Queue) {
    for _ in 0..3 {
        let reply = client.batch_write_item().set_request_items(queue.clone()).send().await.unwrap();
        queue = reply.unprocessed_items().cloned();
        for _ in 0..1 {
            if reset() { queue = original.clone(); break; }
        }
        tokio::time::sleep(duration()).await;
    }
    for _ in 0..3 {
        let reply = client.batch_write_item().set_request_items(queue.clone()).send().await.unwrap();
        queue = reply.unprocessed_items().cloned();
        for _ in 0..1 {
            if reset() { queue = original.clone(); return; }
        }
        tokio::time::sleep(duration()).await;
    }
}

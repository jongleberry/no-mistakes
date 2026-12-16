async fn exits(client: &aws_sdk_dynamodb::Client, mut queue: Queue, original: Queue) {
    for _ in 0..3 {
        let reply = client.batch_write_item().set_request_items(queue.clone()).send().await.unwrap();
        queue = reply.unprocessed_items().cloned();
        tokio::time::sleep(duration()).await;
        if skip() { queue = original.clone(); break; }
    }
    for _ in 0..3 {
        let reply = client.batch_write_item().set_request_items(queue.clone()).send().await.unwrap();
        queue = reply.unprocessed_items().cloned();
        tokio::time::sleep(duration()).await;
        if skip() { queue = original.clone(); return; }
    }
    for _ in 0..3 {
        let reply = client.batch_write_item().set_request_items(queue.clone()).send().await.unwrap();
        queue = reply.unprocessed_items().cloned();
        tokio::time::sleep(duration()).await;
        if skip() { queue = original.clone(); continue; }
    }
}

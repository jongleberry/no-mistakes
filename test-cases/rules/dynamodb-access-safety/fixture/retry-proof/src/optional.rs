async fn batches(client: &aws_sdk_dynamodb::Client, mut queue: Queue) {
    for _ in 0..3 {
        let reply = client.batch_write_item().set_request_items(queue.clone()).send().await.unwrap();
        for _ in 0..1 { if skip() { break; } queue = reply.unprocessed_items().cloned();  }
        tokio::time::sleep(duration()).await;
    }
    for _ in 0..3 {
        let reply = client.batch_write_item().set_request_items(queue.clone()).send().await.unwrap();
        for _ in 0..1 { if use_subset() { queue = reply.unprocessed_items().cloned(); }  }
        tokio::time::sleep(duration()).await;
    }
    for _ in 0..3 {
        let reply = client.batch_write_item().set_request_items(queue.clone()).send().await.unwrap();
        for _ in 0..1 { queue = reply.unprocessed_items().cloned();  }
        tokio::time::sleep(duration()).await;
    }
}

async fn waits_after_skip(client: &aws_sdk_dynamodb::Client, mut queue: Queue, skip: fn(usize) -> bool) {
    for attempt in 0..3 {
        if skip(attempt) { continue }
        tokio::time::sleep(DELAY).await;
        let result = client.batch_write_item().set_request_items(queue.clone()).send().await.unwrap();
        let leftovers = result.unprocessed_items().cloned();
        let next = leftovers;
        queue = next;
    }
}

async fn bypasses_delay(client: &aws_sdk_dynamodb::Client, mut queue: Queue, skip: fn(usize) -> bool, bypass: bool) {
    for attempt in 0..3 {
        if skip(attempt) { continue }
        if !bypass { tokio::time::sleep(DELAY).await; }
        let result = client.batch_write_item().set_request_items(queue.clone()).send().await.unwrap();
        queue = result.unprocessed_items().cloned();
    }
}

async fn aliases_restore(client: &aws_sdk_dynamodb::Client, mut queue: Queue, original: Queue, skip: fn(usize) -> bool, restore: bool) {
    for attempt in 0..3 {
        if skip(attempt) { continue }
        tokio::time::sleep(DELAY).await;
        let result = client.batch_write_item().set_request_items(queue.clone()).send().await.unwrap();
        let mut leftovers = result.unprocessed_items().cloned();
        if restore { leftovers = original.clone(); }
        let next = leftovers;
        queue = next;
    }
}

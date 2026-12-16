async fn restores(client: &aws_sdk_dynamodb::Client, mut queue: Queue, original: Queue, restore: bool) {
    for _ in 0..3 {
        tokio::time::sleep(DELAY).await;
        let result = client.batch_write_item().set_request_items(queue.clone()).send().await.unwrap();
        queue = result.unprocessed_items().cloned();
        'reset: {
            if restore {
                queue = original.clone();
                break 'reset;
            }
            queue = result.unprocessed_items().cloned();
        }
    }
}

async fn shared_subset(client: &aws_sdk_dynamodb::Client, mut queue: Queue, original: Queue, restore: bool) {
    for _ in 0..3 {
        tokio::time::sleep(DELAY).await;
        let result = client.batch_write_item().set_request_items(queue.clone()).send().await.unwrap();
        queue = result.unprocessed_items().cloned();
        'reset: {
            if restore {
                queue = original.clone();
                break 'reset;
            }
            queue = result.unprocessed_items().cloned();
        }
        queue = result.unprocessed_items().cloned();
    }
}

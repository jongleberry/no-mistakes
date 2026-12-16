async fn subsets(client: &aws_sdk_dynamodb::Client, mut queue: Queue, choose: fn(usize) -> bool) {
    for attempt in 0..3 {
        tokio::time::sleep(DELAY).await;
        if choose(attempt) {
            let result = client.batch_write_item().set_request_items(queue.clone()).send().await.unwrap();
            queue = result.unprocessed_items().cloned();
        } else {
            let result = client.batch_write_item().set_request_items(queue.clone()).send().await.unwrap();
            queue = result.unprocessed_items().cloned();
        }
    }
}

async fn restores(client: &aws_sdk_dynamodb::Client, mut queue: Queue, choose: fn(usize) -> bool, original: Queue, restore: bool) {
    for attempt in 0..3 {
        tokio::time::sleep(DELAY).await;
        if choose(attempt) {
            let result = client.batch_write_item().set_request_items(queue.clone()).send().await.unwrap();
            queue = result.unprocessed_items().cloned();
        } else {
            let result = client.batch_write_item().set_request_items(queue.clone()).send().await.unwrap();
            queue = result.unprocessed_items().cloned();
            if restore { queue = original.clone(); }
        }
    }
}

async fn shared_leftovers(client: &aws_sdk_dynamodb::Client, mut queue: Queue, choose: fn(usize) -> bool) {
    for attempt in 0..3 {
        tokio::time::sleep(DELAY).await;
        let leftovers;
        if choose(attempt) {
            let result = client.batch_write_item().set_request_items(queue.clone()).send().await.unwrap();
            leftovers = result.unprocessed_items().cloned();
        } else {
            let result = client.batch_write_item().set_request_items(queue.clone()).send().await.unwrap();
            leftovers = result.unprocessed_items().cloned();
        }
        queue = leftovers;
    }
}

async fn retries_at_once(client: &aws_sdk_dynamodb::Client, mut items: Items) -> Items {
    let mut n = 0;
    while items.is_some() && n < 5 {
        let r = client.batch_write_item().set_request_items(items).send().await.unwrap();
        items = r.unprocessed_items().cloned();
        n += 1;
    }
    items
}

async fn waits_between_tries(client: &aws_sdk_dynamodb::Client, mut items: Items) -> Items {
    let mut n = 0;
    while items.is_some() && n < 5 {
        let r = client.batch_write_item().set_request_items(items).send().await.unwrap();
        items = r.unprocessed_items().cloned();
        n += 1;
        tokio::time::sleep(pause(n)).await;
    }
    items
}

async fn no_limit(client: &aws_sdk_dynamodb::Client, mut items: Items) -> usize {
    let mut n = 0;
    while items.is_some() {
        let r = client.batch_write_item().set_request_items(items).send().await.unwrap();
        items = r.unprocessed_items().cloned();
        n += 1;
        tokio::time::sleep(pause(n)).await;
    }
    n
}

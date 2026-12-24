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

async fn rebuilt_in_closure(client: &aws_sdk_dynamodb::Client, mut items: Items) {
    while !items.is_empty() {
        let r = client.batch_write_item().set_request_items(items.clone()).send().await.unwrap();
        r.unprocessed_items().into_iter().for_each(|left| { items = left.clone(); });
    }
}

async fn typed_copy_in_inner_loop(client: &aws_sdk_dynamodb::Client, mut items: Items) -> Items {
    let mut n = 0;
    while items.is_some() && n < 5 {
        let r = client.batch_write_item().set_request_items(items).send().await.unwrap();
        n += 1;
        for _ in [0] {
            let next: Items = r.unprocessed_items().cloned();
            items = next;
        }
        tokio::time::sleep(pause(n)).await;
    }
    items
}

async fn rebuilt_in_bare_loop(client: &aws_sdk_dynamodb::Client, mut items: Items) {
    while !items.is_empty() {
        let r = client.batch_write_item().set_request_items(items.clone()).send().await.unwrap();
        loop {
            items = r.unprocessed_items().cloned().unwrap_or_default();
            if done() { break; }
        }
    }
}

async fn rebuilt_by_mutable_reference(client: &aws_sdk_dynamodb::Client, mut items: Items) {
    while !items.is_empty() {
        let r = client.batch_write_item().set_request_items(items.clone()).send().await.unwrap();
        keep_unprocessed(&mut items, r.unprocessed_items());
    }
}

async fn full_batch_beside_bare_loop(client: &aws_sdk_dynamodb::Client, items: Items) {
    while !items.is_empty() {
        let r = client.batch_write_item().set_request_items(items.clone()).send().await.unwrap();
        note(r.unprocessed_items());
        loop {
            if done() { break; }
        }
    }
}

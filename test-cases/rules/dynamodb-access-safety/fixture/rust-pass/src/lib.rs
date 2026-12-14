pub async fn rust_bounded_query(client: &aws_sdk_dynamodb::Client, pk: &str) {
    let mut exclusive_start_key = None;
    for _page in 0..5 {
        let res = client
            .query()
            .table_name("orders")
            .key_condition_expression("pk = :pk AND sk >= :sk")
            .set_exclusive_start_key(exclusive_start_key)
            .limit(50)
            .send()
            .await
            .unwrap();
        let _items = res.items();
        exclusive_start_key = res.last_evaluated_key().cloned();
        if exclusive_start_key.is_none() {
            break;
        }
    }
}

pub async fn rust_single_page_lookup(client: &aws_sdk_dynamodb::Client, pk: &str) {
    let res = client
        .query()
        .table_name("orders")
        .key_condition_expression("pk = :pk")
        .limit(1)
        .send()
        .await
        .unwrap();
    let _first = res.items().first();
}

pub async fn rust_good_batch_and_writes(client: &aws_sdk_dynamodb::Client, pk: &str, tenant: &str) {
    let _ = client
        .put_item()
        .table_name("orders")
        .item("pk", AttributeValue::S(pk.to_string()))
        .item("tenantId", AttributeValue::S(tenant.to_string()))
        .send()
        .await;

    let _ = client
        .put_item()
        .table_name("sessions")
        .item("pk", AttributeValue::S(pk.to_string()))
        .item("expiresAt", AttributeValue::N("1900000000".into()))
        .send()
        .await;

    let mut pending = vec![w1];
    for attempt in 0..3 {
        let resp = client
            .batch_write_item()
            .request_items("orders", pending.clone())
            .send()
            .await
            .unwrap();
        let Some(unprocessed) = resp.unprocessed_items() else {
            break;
        };
        if unprocessed.is_empty() {
            break;
        }
        pending = next_pending(unprocessed);
        tokio::time::sleep(std::time::Duration::from_millis(25 * (attempt + 1))).await;
    }
}

pub async fn rust_unknown_dynamic(client: &aws_sdk_dynamodb::Client, table_name: &str, kce: &str) {
    let _ = client
        .query()
        .table_name(table_name)
        .key_condition_expression(kce)
        .limit(1)
        .send()
        .await;
}

pub fn rust_iterator_scan_not_dynamodb(values: &[i32]) -> Vec<i32> {
    values
        .iter()
        .scan(0, |acc, &x| {
            *acc += x;
            Some(*acc)
        })
        .collect()
}

pub async fn rust_single_batch_checks_unprocessed(
    client: &aws_sdk_dynamodb::Client,
) -> Result<(), &'static str> {
    let resp = client
        .batch_write_item()
        .request_items("orders", vec![w1])
        .send()
        .await
        .map_err(|_| "send failed")?;
    if resp.unprocessed_items().is_some_and(|u| !u.is_empty()) {
        return Err("unprocessed");
    }
    Ok(())
}

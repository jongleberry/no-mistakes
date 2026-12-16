async fn both_reset(client: &aws_sdk_dynamodb::Client, alternate: bool) {
    let mut query = client.query().table_name("orders").index_name("by-customer")
        .key_condition_expression("customerId = :id").consistent_read(true);
    if alternate {
        query = query.consistent_read(false);
    } else {
        query = query.set_consistent_read(None);
    }
    query.send().await;
}

async fn only_one_resets(client: &aws_sdk_dynamodb::Client, alternate: bool) {
    let mut query = client.query().table_name("orders").index_name("by-customer")
        .key_condition_expression("customerId = :id").consistent_read(true);
    if alternate {
        query = query.consistent_read(false);
    }
    query.send().await;
}

async fn dynamic_reset(client: &aws_sdk_dynamodb::Client, alternate: bool, value: Option<bool>) {
    let mut query = client.query().table_name("orders").index_name("by-customer")
        .key_condition_expression("customerId = :id").consistent_read(true);
    if alternate {
        query = query.set_consistent_read(value);
    } else {
        query = query.consistent_read(false);
    }
    query.send().await;
}

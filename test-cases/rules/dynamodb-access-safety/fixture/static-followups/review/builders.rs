pub async fn indexes(client: &aws_sdk_dynamodb::Client, flag: bool) {
    let mut replaced = client.query().table_name("orders").key_condition_expression("pk = :p").index_name("legacy");
    { replaced = replaced.index_name("byDate"); }
    replaced.send().await;

    let mut optional = client.query().table_name("orders").key_condition_expression("pk = :p").index_name("legacy");
    if flag { optional = optional.index_name("byDate"); }
    optional.send().await;

    let mut both = client.query().table_name("orders").key_condition_expression("pk = :p").index_name("legacy");
    if flag { both = both.index_name("byDate"); } else { both = both.index_name("byStatus"); }
    both.send().await;

    let mut strong = client.query().table_name("orders").key_condition_expression("pk = :p").index_name("byDate").consistent_read(false);
    if flag { strong = strong.index_name("byStatus").consistent_read(true); }
    strong.send().await;

    let mut local = client.query().table_name("orders").key_condition_expression("pk = :p").index_name("byDate").consistent_read(true);
    if flag { local = local.index_name("byStatus").consistent_read(false); }
    local.send().await;
}

pub async fn overrides(client: &aws_sdk_dynamodb::Client, flag: bool) {
    let mut updated = client.query().table_name("orders").key_condition_expression("pk = :p").index_name("byDate").consistent_read(false);
    if !flag {} else { updated = updated.index_name("byStatus").consistent_read(true); }
    updated.consistent_read(false).send().await;

    let mut changed = client.query().table_name("orders").key_condition_expression("pk = :p").index_name("byDate").consistent_read(true);
    if flag { changed = changed.index_name("byStatus").consistent_read(false); }
    changed.index_name("byStatus").send().await;
}

pub async fn returns(client: &aws_sdk_dynamodb::Client, flag: bool, other: bool) {
    let mut first = client.query().table_name("orders").key_condition_expression("pk = :p").index_name("legacy");
    if flag { return; } else { first = first.index_name("byDate"); }
    first.send().await;
    let mut second = client.query().table_name("orders").key_condition_expression("pk = :p").index_name("legacy");
    if other { second = second.index_name("byDate"); } else { return; }
    second.send().await;
}

use aws_sdk_dynamodb::Client;
pub async fn guards(client: &Client, table: Option<&str>, flag: bool) {
    let Some(name) = table else { return };
    client.scan().table_name(name).send().await;
}
pub async fn breaks(client: &Client, flag: bool) {
    'done: { break 'done; }
    client.scan().table_name("orders").send().await;
}
pub async fn loops(client: &Client, flag: bool) {
    let mut q = client.query().table_name("orders").index_name("byStatus").key_condition_expression("pk = :p").consistent_read(false);
    while flag { q = q.consistent_read(true); break; }
    q.send().await;
    let mut q = client.query().table_name("orders").index_name("byStatus").key_condition_expression("pk = :p").consistent_read(false);
    for _ in 0..3 { if flag { q = q.consistent_read(true); break; } }
    q.send().await;
    for skip in [flag, false] {
        let mut q = client.query().table_name("orders").index_name("byStatus").key_condition_expression("pk = :p").consistent_read(false);
        if skip { q = q.consistent_read(true); continue; }
        q.send().await;
    }
}
pub async fn outer(client: &Client) {
    helper(client).await;
    return;
    async fn helper(client: &Client) {
        client.scan().table_name("orders").send().await;
    }
}

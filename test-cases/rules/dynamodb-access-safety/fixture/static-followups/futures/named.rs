pub async fn named(client: &aws_sdk_dynamodb::Client, flag: bool) {
    let mut q = client.query().table_name("orders").key_condition_expression("pk = :p").index_name("legacy");
    let pending = async { q = client.query().table_name("orders").key_condition_expression("pk = :p").index_name("byDate"); };
    pending.await;
    q.send().await;

    let mut q = client.query().table_name("orders").key_condition_expression("pk = :p").index_name("legacy");
    {
        let pending = async { q = client.query().table_name("orders").key_condition_expression("pk = :p").index_name("byDate"); };
        if flag { pending.await; }
    }
    q.send().await;

    let mut q = client.query().table_name("orders").key_condition_expression("pk = :p").index_name("byDate");
    let pending = async { q = client.query().table_name("orders").key_condition_expression("pk = :p").index_name("legacy"); };
    drop(pending);
    q.send().await;

    let mut q = client.query().table_name("orders").key_condition_expression("pk = :p").index_name("byDate");
    let pending = async { q = client.query().table_name("orders").key_condition_expression("pk = :p").index_name("legacy"); };
    (pending).await;
    q.send().await;
}

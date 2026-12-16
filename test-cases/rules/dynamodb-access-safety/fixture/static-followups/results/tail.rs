pub async fn tail(client: &aws_sdk_dynamodb::Client, check: Result<(), ()>) {
    let mut q = client.query().table_name("orders").index_name("byStatus").key_condition_expression("pk = :p").consistent_read(true);
    let pending = async {
        async { check }.await?;
        q = client.query().table_name("orders").index_name("byStatus").key_condition_expression("pk = :p").consistent_read(false);
        Ok::<(), ()>(())
    };
    let _ = pending.await;
    q.send().await;

    let mut q = client.query().table_name("orders").index_name("byStatus").key_condition_expression("pk = :p").consistent_read(true);
    let _ = async {
        async { Ok::<(), ()>(()) }.await?;
        q = client.query().table_name("orders").index_name("byStatus").key_condition_expression("pk = :p").consistent_read(false);
        Ok::<(), ()>(())
    }.await;
    q.send().await;
}

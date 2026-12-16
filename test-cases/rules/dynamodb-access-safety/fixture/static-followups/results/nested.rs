pub async fn always_error(client: &aws_sdk_dynamodb::Client, failed: bool) {
    let mut q = client.query().table_name("orders").index_name("byStatus").key_condition_expression("pk = :p").consistent_read(true);
    let _ = async {
        async { q = client.query().table_name("orders").index_name("byStatus").key_condition_expression("pk = :p").consistent_read(false); Err::<(), ()>(()) }.await?;

        Ok::<(), ()>(())
    }.await;
    q.send().await;
}
pub async fn tail_if(client: &aws_sdk_dynamodb::Client, failed: bool) {
    let mut q = client.query().table_name("orders").index_name("byStatus").key_condition_expression("pk = :p").consistent_read(true);
    let _ = async {
        async { if failed { q = client.query().table_name("orders").index_name("byStatus").key_condition_expression("pk = :p").consistent_read(false); Err(()) } else { Ok(()) } }.await?;
        q = client.query().table_name("orders").index_name("byStatus").key_condition_expression("pk = :p").consistent_read(false);
        Ok::<(), ()>(())
    }.await;
    q.send().await;
}
pub async fn forwarded(client: &aws_sdk_dynamodb::Client, failed: bool) {
    let mut q = client.query().table_name("orders").index_name("byStatus").key_condition_expression("pk = :p").consistent_read(true);
    let _ = async {
        async { async { Ok::<(), ()>(()) }.await }.await?;
        q = client.query().table_name("orders").index_name("byStatus").key_condition_expression("pk = :p").consistent_read(false);
        Ok::<(), ()>(())
    }.await;
    q.send().await;
}
pub async fn reachable(client: &aws_sdk_dynamodb::Client, failed: bool) {
    let mut q = client.query().table_name("orders").index_name("byStatus").key_condition_expression("pk = :p").consistent_read(true);
    let _ = async {
        async { if failed { Err(()) } else { Ok(()) } }.await?;
        q = client.query().table_name("orders").index_name("byStatus").key_condition_expression("pk = :p").consistent_read(false);
        Ok::<(), ()>(())
    }.await;
    q.send().await;
}

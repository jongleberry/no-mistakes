pub async fn reads(client: &aws_sdk_dynamodb::Client, check: Result<(), ()>) -> Result<(), ()> {
    let mut q = client.query().table_name("orders").key_condition_expression("pk = :p").index_name("legacy");
    let pending = async {
        check?;
        q = client.query().table_name("orders").key_condition_expression("pk = :p").index_name("byDate");
        Ok::<(), ()>(())
    };
    pending.await?;
    q.send().await;

    let mut q = client.query().table_name("orders").key_condition_expression("pk = :p");
    let pending = async {
        check?;
        q = client.query().table_name("orders").key_condition_expression("pk = :p").index_name("legacy");
        Ok::<(), ()>(())
    };
    let _ = pending.await;
    q.send().await;

    let mut q = client.query().table_name("orders").key_condition_expression("pk = :p");
    if check.is_ok() { q = q.index_name("byDate"); }
    q.send().await;
    Ok(())
}

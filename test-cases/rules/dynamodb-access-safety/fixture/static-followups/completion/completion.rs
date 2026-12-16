pub async fn completion(client: &aws_sdk_dynamodb::Client, skip: bool) {
    let mut q = client.query().table_name("orders").key_condition_expression("pk = :p").index_name("legacy");
    let pending = async {
        if skip { return; }
        q = client.query().table_name("orders").key_condition_expression("pk = :p").index_name("byDate");
    };
    pending.await;
    q.send().await;

    let mut q = client.query().table_name("orders").key_condition_expression("pk = :p").index_name("legacy");
    async {
        let _nested = || { if skip { return; } };
        let _inner = async { if skip { return; } };
        q = client.query().table_name("orders").key_condition_expression("pk = :p").index_name("byDate");
    }.await;
    q.send().await;

    let mut q = client.query().table_name("orders").key_condition_expression("pk = :p").index_name("byDate");
    let pending = async { q = client.query().table_name("orders").key_condition_expression("pk = :p").index_name("legacy"); };
    Box::pin(pending).await;
    q.send().await;

    let mut q = client.query().table_name("orders").key_condition_expression("pk = :p").index_name("byDate");
    let pending = async { q = client.query().table_name("orders").key_condition_expression("pk = :p").index_name("legacy"); };
    drop(Box::pin(pending));
    q.send().await;
}

pub async fn fallible(client: &aws_sdk_dynamodb::Client, check: Result<(), ()>) {
    let mut q = client.query().table_name("orders").key_condition_expression("pk = :p").index_name("legacy");
    let pending = async {
        check?;
        q = client.query().table_name("orders").key_condition_expression("pk = :p").index_name("byDate");
        Ok::<(), ()>(())
    };
    let _ = pending.await;
    q.send().await;
}

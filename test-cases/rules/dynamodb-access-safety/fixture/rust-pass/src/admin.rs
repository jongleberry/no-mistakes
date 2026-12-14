pub async fn admin_export_scan(client: &aws_sdk_dynamodb::Client, cursor: Option<String>) {
    let res = client
        .scan()
        .table_name("orders")
        .exclusive_start_key(cursor)
        .limit(100)
        .send()
        .await
        .unwrap();
    let _ = (res.items(), res.last_evaluated_key());
}

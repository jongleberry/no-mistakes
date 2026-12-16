pub async fn check(client: &aws_sdk_dynamodb::Client) {
    client.scan().table_name("orders").send().await;
}

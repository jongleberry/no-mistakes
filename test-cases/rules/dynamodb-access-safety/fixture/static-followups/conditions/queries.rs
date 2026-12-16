pub async fn check(client: &aws_sdk_dynamodb::Client) {
    client.query().table_name("orders").key_condition_expression("pk = :pk OR sk = :sk").send().await;
    client.query().table_name("orders").key_condition_expression("pk = :pk AND sk <> :sk").send().await;
    client.query().table_name("orders").key_condition_expression("pk = :pk AND sk BETWEEN :a AND :b OR sk = :sk").send().await;
    client.query().table_name("orders").key_condition_expression("pk = :pk AND begins_with(sk, :s, :extra)").send().await;
    client.query().table_name("orders").key_condition_expression("wrong = :pk").send().await;
    client.query().table_name("orders").key_condition_expression("pk = :pk AND sk BETWEEN :a AND :b").send().await;
    client.query().table_name("orders").key_condition_expression("pk = :OR AND begins_with(sk, :s)").send().await;
    client.query().table_name("orders").key_condition_expression("pk = :pk AND sk <= :high").send().await;
}

pub async fn unknown(client: &aws_sdk_dynamodb::Client, condition: String) {
    client.query().table_name("orders").key_condition_expression(condition).send().await;
}

use aws_sdk_dynamodb::Client;

async fn check(client: &Client, logger: &Logger, table: String, expression: String, item: Item) {
    logger.scan().table_name("orders").send().await;
    client.scan().table_name("orders").send().await;
    client.query().table_name(table).key_condition_expression("pk = :p").send().await;
    client.query().table_name("orders").key_condition_expression(expression).send().await;
    client.put_item().table_name("orders").set_item(Some(item)).send().await;
}

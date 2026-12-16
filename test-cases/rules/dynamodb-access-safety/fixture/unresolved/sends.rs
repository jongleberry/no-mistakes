use aws_sdk_dynamodb::Client;

async fn check(client: &Client, logger: &Logger, table: String, expression: String, item: Item) {
    logger.scan().table_name("orders").send().await;
    client.scan().table_name("orders").send().await;
    client.query().table_name(table).key_condition_expression("pk = :p").send().await;
    client.query().table_name("orders").key_condition_expression(expression).send().await;
    client.put_item().table_name("orders").set_item(Some(item)).send().await;
}

async fn wrapped(gateway: &Gateway, client: &Client, flag: bool) {
    gateway.scan().table_name("orders").send().await;
    let mut put = client.put_item();
    let mut query = client.query();
    if flag {
        put = put.table_name("other");
        query = query.table_name("other");
    } else {
        put = put.table_name("orders");
        query = query.table_name("orders");
    }
    put.send().await;
    query.send().await;
}

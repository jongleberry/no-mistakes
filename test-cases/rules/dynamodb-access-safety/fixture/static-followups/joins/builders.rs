pub async fn choose(client: &aws_sdk_dynamodb::Client, flag: bool) {
    let mut query = client.query().table_name("orders").index_name("missingA");
    if flag {
        query = client.query().table_name("orders").index_name("missingB");
    }
    query.send().await;
    client.query().table_name("orders").index_name("other").send().await;
}

pub async fn cleared(client: &aws_sdk_dynamodb::Client, flag: bool) {
    let mut query = client.query().table_name("orders").index_name("missingA");
    if flag {
        query = client.query().table_name("orders").index_name("missingB");
    }
    query.set_index_name(None).key_condition_expression("pk = :pk").send().await;
}

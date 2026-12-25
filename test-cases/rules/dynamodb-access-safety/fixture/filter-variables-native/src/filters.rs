use aws_sdk_dynamodb::Client;

pub async fn literal(client: &Client) {
    let _ = client.query().table_name("orders").key_condition_expression("pk = :pk").filter_expression("active = :yes").send().await;
}

pub async fn parameter(client: &Client, filter: String) {
    let _ = client.query().table_name("orders").key_condition_expression("pk = :pk").filter_expression(filter).send().await;
}

pub async fn function_result(client: &Client) {
    let _ = client.query().table_name("orders").key_condition_expression("pk = :pk").filter_expression(build()).send().await;
}

pub async fn optional_parameter(client: &Client, filter: Option<String>) {
    let _ = client.query().table_name("orders").key_condition_expression("pk = :pk").set_filter_expression(filter).send().await;
}

pub async fn some_variable(client: &Client, filter: String) {
    let _ = client.query().table_name("orders").key_condition_expression("pk = :pk").set_filter_expression(Some(filter)).send().await;
}

pub async fn added_in_branch(client: &Client, open_only: bool) {
    let mut query = client.query().table_name("orders").key_condition_expression("pk = :pk");
    if open_only {
        query = query.filter_expression("active = :yes");
    }
    let _ = query.send().await;
}

pub async fn paginator(client: &Client, filter: String) {
    let _ = client.query().table_name("orders").key_condition_expression("pk = :pk").filter_expression(filter).into_paginator().send();
}

pub async fn clean_none(client: &Client) {
    let _ = client.query().table_name("orders").key_condition_expression("pk = :pk").set_filter_expression(None).send().await;
}

pub async fn clean_typed_none(client: &Client) {
    let _ = client.query().table_name("orders").key_condition_expression("pk = :pk").set_filter_expression(None::<String>).send().await;
}

pub async fn clean_removed(client: &Client, filter: String) {
    let _ = client.query().table_name("orders").key_condition_expression("pk = :pk").filter_expression(filter).set_filter_expression(None).send().await;
}

pub async fn clean_no_filter(client: &Client) {
    let _ = client.query().table_name("orders").key_condition_expression("pk = :pk").send().await;
}

pub async fn clean_sort_key(client: &Client, filter: String) {
    let _ = client.query().table_name("orders").key_condition_expression("pk = :pk AND sk > :sk").filter_expression(filter).send().await;
}

pub async fn clean_unknown_key_condition(client: &Client, condition: String, filter: String) {
    let _ = client.query().table_name("orders").key_condition_expression(condition).filter_expression(filter).send().await;
}

pub async fn scan(client: &Client, filter: String) {
    let _ = client.scan().table_name("orders").filter_expression(filter).send().await;
}

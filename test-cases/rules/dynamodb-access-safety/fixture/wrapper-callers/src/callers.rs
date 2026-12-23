use aws_sdk_dynamodb::{types::AttributeValue, Client};
use std::sync::LazyLock;

static LAZY: LazyLock<Client> = LazyLock::new(build);

async fn read_static() {
    let _ = LAZY.get_item().table_name("t").key("tenantId", AttributeValue::S(tenant())).send().await;
}
async fn read_param(client: &Client) {
    let _ = client.get_item().table_name("t").key("tenantId", AttributeValue::S(tenant())).send().await;
}
async fn list(client: &Client) {
    let _ = client.query().table_name("t").key_condition_expression("tenantId = :t").limit(1).send().await;
}
async fn untenanted() {
    let _ = LAZY.get_item().table_name("t").key("id", AttributeValue::S(tenant())).send().await; // report: missing-tenant-key
}
async fn scan_all() {
    let _ = LAZY.scan().table_name("t").send().await; // report: scan
}
async fn audited() {
    let _ = LAZY.get_item().table_name("t").key("tenantId", AttributeValue::S(tenant())).send().await;
}
async fn through() {
    read_static().await;
}

pub async fn callers(client: &Client, ids: Vec<String>) {
    read_static().await;
    read_param(client).await;
    list(client).await;
    untenanted().await;
    scan_all().await; // report: scan
    through().await;
    self::read_static().await;
    for id in &ids {
        note(id);
        read_param(client).await; // report: per-row-read
    }
    // A configured wrapper forwards what it is given.
    audited().await; // report: unanalyzable
    forward(client).await;
}

mod child {
    use super::*;

    pub async fn through_glob() {
        read_static().await;
    }
}

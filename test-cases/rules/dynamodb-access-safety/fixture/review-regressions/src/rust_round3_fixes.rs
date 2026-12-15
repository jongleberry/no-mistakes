pub async fn rust_setters_replace_earlier_values(
    client: &aws_sdk_dynamodb::Client,
    flag: bool,
    dyn_tbl: &str,
) {
    let _ = client
        .query()
        .table_name("orders")
        .index_name("by-customer")
        .consistent_read(true)
        .set_consistent_read(Some(false))
        .key_condition_expression("customerId = :c")
        .limit(1)
        .send()
        .await;

    let _ = client
        .query()
        .table_name("orders")
        .index_name("by-customer")
        .consistent_read(true)
        .consistent_read(flag)
        .key_condition_expression("customerId = :c")
        .limit(1)
        .send()
        .await;

    let _ = client
        .query()
        .table_name("orders")
        .index_name("nonexistent")
        .set_index_name(None)
        .key_condition_expression("pk = :p")
        .limit(1)
        .send()
        .await;

    let _ = client
        .query()
        .table_name("orders")
        .filter_expression("a = :a")
        .set_filter_expression(None)
        .key_condition_expression("pk = :p")
        .limit(1)
        .set_limit(None)
        .set_table_name(Some(dyn_tbl))
        .send()
        .await;
}

pub async fn rust_scan_override_after_branch(
    client: &aws_sdk_dynamodb::Client,
    flag: bool,
    dyn_tbl: &str,
) {
    let mut s = client.scan().table_name("orders");
    if flag {
        s = s.table_name("archived_orders");
    }
    let _ = s.table_name(dyn_tbl).send().await;
}

pub async fn rust_tx_targets_and_branches(client: &aws_sdk_dynamodb::Client, flag: bool) {
    let _ = client
        .transact_write_items()
        .transact_items(
            TransactWriteItem::builder()
                .put(
                    Put::builder()
                        .table_name("orders")
                        .item("pk", AttributeValue::S("PK1".into()))
                        .item("sk", AttributeValue::S("SK1".into()))
                        .item("name", AttributeValue::S("Alice".into()))
                        .build(),
                )
                .build(),
        )
        .transact_items(
            TransactWriteItem::builder()
                .update(
                    Update::builder()
                        .table_name("orders")
                        .key("pk", AttributeValue::S("PK1".into()))
                        .key("sk", AttributeValue::S("SK1".into()))
                        .build(),
                )
                .build(),
        )
        .send()
        .await;

    let mut tx = client
        .transact_write_items()
        .transact_items(
            TransactWriteItem::builder()
                .put(
                    Put::builder()
                        .table_name("orders")
                        .item("pk", AttributeValue::S("B1".into()))
                        .item("sk", AttributeValue::S("S1".into()))
                        .build(),
                )
                .build(),
        )
        .transact_items(
            TransactWriteItem::builder()
                .delete(
                    Delete::builder()
                        .table_name("orders")
                        .key("pk", AttributeValue::S("B1".into()))
                        .key("sk", AttributeValue::S("S1".into()))
                        .build(),
                )
                .build(),
        );
    if flag {
        tx = tx.set_transact_items(Some(vec![
            TransactWriteItem::builder()
                .put(
                    Put::builder()
                        .table_name("orders")
                        .item("pk", AttributeValue::S("B2".into()))
                        .item("sk", AttributeValue::S("S2".into()))
                        .build(),
                )
                .build(),
            TransactWriteItem::builder()
                .update(
                    Update::builder()
                        .table_name("orders")
                        .key("pk", AttributeValue::S("B2".into()))
                        .key("sk", AttributeValue::S("S2".into()))
                        .build(),
                )
                .build(),
        ]));
    }
    let _ = tx.send().await;

    let mut clean_tx = client.transact_write_items().transact_items(
        TransactWriteItem::builder()
            .put(
                Put::builder()
                    .table_name("orders")
                    .item("pk", AttributeValue::S("C1".into()))
                    .item("sk", AttributeValue::S("S1".into()))
                    .build(),
            )
            .build(),
    );
    if flag {
        clean_tx = clean_tx.set_transact_items(Some(vec![
            TransactWriteItem::builder()
                .put(
                    Put::builder()
                        .table_name("orders")
                        .item("pk", AttributeValue::S("C1".into()))
                        .item("sk", AttributeValue::S("S1".into()))
                        .build(),
                )
                .build(),
            TransactWriteItem::builder()
                .put(
                    Put::builder()
                        .table_name("orders")
                        .item("pk", AttributeValue::S("C2".into()))
                        .item("sk", AttributeValue::S("S2".into()))
                        .build(),
                )
                .build(),
        ]));
    }
    let _ = clean_tx.send().await;
}

mod sdk_mod {
    use aws_sdk_dynamodb::Client;
    pub async fn ok_query(c: &Client) {
        let _ = c
            .query()
            .table_name("orders")
            .key_condition_expression("pk = :p")
            .limit(1)
            .send()
            .await;
    }
}

mod non_sdk_mod {
    pub struct Client;
    impl Client {
        pub fn scan(&self) -> Self {
            Self
        }
        pub async fn send(&self) {}
    }
    pub async fn fake_scan(c: &Client) {
        let _ = c.scan().send().await;
    }
}

mod real_storage {
    pub struct Repo {
        pub client: aws_sdk_dynamodb::Client,
    }
}

mod test_storage {
    pub struct FakeClient;
    impl FakeClient {
        pub fn scan(&self) -> Self {
            Self
        }
        pub async fn send(&self) {}
    }
    pub struct Repo {
        pub client: FakeClient,
    }
}

use crate::real_storage as storage;

pub async fn block_alias_shadow_helper() {
    use crate::test_storage as storage;
    let r = storage::Repo {
        client: test_storage::FakeClient,
    };
    let _ = r.client.scan().send().await;
}

pub async fn sibling_real_repo_scan(repo: storage::Repo) {
    let _ = repo.client.scan().table_name("orders").send().await;
}

async fn custom_exec(_tbl: &str) {}

pub async fn rust_nested_and_guards(client: &aws_sdk_dynamodb::Client, val: Option<i32>) {
    let _ = client
        .query()
        .table_name({
            let _ = client.scan().table_name("orders").send().await;
            "orders"
        })
        .key_condition_expression("pk = :p")
        .limit(1)
        .send()
        .await;

    let b = client.query().table_name({
        let _ = client.scan().table_name("orders").send().await;
        "orders"
    });
    let _ = b.key_condition_expression("pk = :p").limit(1).send().await;

    custom_exec({
        let _ = client.scan().table_name("orders").send().await;
        "orders"
    })
    .await;

    match val {
        Some(x)
            if x > 0
                && {
                    let _ = client.scan().table_name("orders").send().await;
                    true
                } => {}
        _ => {}
    }
}

pub async fn rust_awaited_async_block_tail_return(
    client: &aws_sdk_dynamodb::Client,
    keys: Vec<KeysAndAttributes>,
) -> Result<BatchGetItemOutput, SdkError> {
    async move {
        client
            .batch_get_item()
            .request_items("orders", keys)
            .send()
            .await
    }
    .await
}

pub async fn rust_discarded_async_block(
    client: &aws_sdk_dynamodb::Client,
    keys: Vec<KeysAndAttributes>,
) {
    let _ = async move {
        client
            .batch_get_item()
            .request_items("orders", keys)
            .send()
            .await
    }
    .await;
}

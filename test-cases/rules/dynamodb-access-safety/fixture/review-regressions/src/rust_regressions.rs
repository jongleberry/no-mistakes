struct OtherClient;

impl OtherClient {
    async fn scan(&self) -> Self {
        Self
    }
    fn table_name(self, _name: &str) -> Self {
        self
    }
    async fn send(self) -> Result<(), ()> {
        Ok(())
    }
}

pub struct Repo {
    pub ddb: aws_sdk_dynamodb::Client,
}

impl Repo {
    pub async fn repo_scan(&self) {
        let _ = self.ddb.scan().table_name("orders").send().await;
    }
}

pub async fn non_dynamo_client_ignored(other: &OtherClient) {
    let _ = other.scan().table_name("orders").send().await;
    let local = OtherClient;
    let _ = local.scan().table_name("orders").send().await;
}

pub async fn dynamic_index_rust_query(client: &aws_sdk_dynamodb::Client, dyn_idx: &str) {
    let _ = client
        .query()
        .table_name("orders")
        .index_name(dyn_idx)
        .key_condition_expression("customerId = :c AND createdAt >= :s")
        .limit(1)
        .send()
        .await;

    let _ = client
        .query()
        .table_name("orders")
        .set_index_name(None)
        .key_condition_expression("customerId = :c")
        .limit(1)
        .send()
        .await;
}

pub async fn rust_tx_unknown_part_not_duplicate(
    client: &aws_sdk_dynamodb::Client,
    id1: &str,
    id2: &str,
) {
    let _ = client
        .transact_write_items()
        .transact_items(
            TransactWriteItem::builder()
                .update(
                    Update::builder()
                        .table_name("orders")
                        .key("pk", AttributeValue::S("same".into()))
                        .key("sk", AttributeValue::S(id1.into()))
                        .build(),
                )
                .build(),
        )
        .transact_items(
            TransactWriteItem::builder()
                .update(
                    Update::builder()
                        .table_name("orders")
                        .key("pk", AttributeValue::S("same".into()))
                        .key("sk", AttributeValue::S(id2.into()))
                        .build(),
                )
                .build(),
        )
        .send()
        .await;
}

pub async fn rust_vec_scope_producer() {
    let items = vec![tx1, tx2, tx3];
    let _ = items;
}

pub async fn rust_vec_scope_param_consumer(
    client: &aws_sdk_dynamodb::Client,
    items: Option<Vec<TransactWriteItem>>,
) {
    let _ = client.transact_write_items().set_transact_items(items).send().await;
}

pub async fn rust_vec_shadow_and_mutation(
    client: &aws_sdk_dynamodb::Client,
    extra: Option<Vec<TransactWriteItem>>,
) {
    let items = vec![tx1, tx2, tx3];
    {
        let items = extra;
        let _ = client.transact_write_items().set_transact_items(items).send().await;
    }
    let _ = items;

    let mut mutated = vec![tx1];
    mutated.push(tx2);
    mutated.push(tx3);
    let _ = client
        .transact_write_items()
        .set_transact_items(Some(mutated))
        .send()
        .await;
}

pub async fn rust_transformed_results(client: &aws_sdk_dynamodb::Client) -> Result<(), ()> {
    let res = client
        .query()
        .table_name("orders")
        .key_condition_expression("pk = :pk")
        .send()
        .await
        .map_err(|_| ())?;
    let _ = res.items();
    Ok(res).map(|_| ())
}

pub async fn rust_direct_ok_query(
    client: &aws_sdk_dynamodb::Client,
) -> Result<QueryOutput, ()> {
    let res = client
        .query()
        .table_name("orders")
        .key_condition_expression("pk = :pk")
        .send()
        .await
        .map_err(|_| ())?;
    Ok(res)
}

pub async fn rust_direct_ok_batch(
    client: &aws_sdk_dynamodb::Client,
) -> Result<BatchWriteItemOutput, ()> {
    let res = client
        .batch_write_item()
        .request_items("orders", vec![w1])
        .send()
        .await
        .map_err(|_| ())?;
    Ok(res)
}

pub async fn rust_nested_block_clears_vec(
    client: &aws_sdk_dynamodb::Client,
    cond: bool,
) {
    let mut items = vec![tx1, tx2, tx3];
    if cond {
        items.clear();
    }
    let _ = client.transact_write_items().set_transact_items(Some(items)).send().await;
}

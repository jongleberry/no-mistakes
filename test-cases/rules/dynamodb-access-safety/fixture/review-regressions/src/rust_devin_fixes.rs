use aws_sdk_dynamodb as ddb;
use aws_sdk_dynamodb::{Client, *};

async fn local_init_scan(client: &ddb::Client, opt: Option<i32>) -> Result<(), ()> {
    let res = client.scan().table_name("orders").send().await;
    let _v = match opt {
        Some(v) => v,
        None => {
            let _diverge = client.scan().table_name("orders").send().await;
            return Err(());
        }
    };
    let _ok = res;
    Ok(())
}

async fn branch_builder_updates(client: &Client, small: bool, extra: bool) -> Result<(), ()> {
    if let Some(_) = client.scan().table_name("orders").limit(5).send().await.ok() {}
    while small {
        let _ = client.query().table_name("orders").key_condition_expression("pk = :p").limit(1).send().await;
        break;
    }
    while let Some(_) = Some(1) {
        break;
    }
    loop {
        break;
    }

    let mut req = client.scan().table_name("orders");
    if small {
        req = req.consistent_read(true);
        if extra {
            req = req.limit(10);
        }
    }
    let _ = req.send().await;

    let mut local_shadow = client.scan().table_name("orders");
    local_shadow = local_shadow.limit(10);
    let _ = local_shadow.send().await;

    let mut expr_req = client
        .scan()
        .table_name("orders")
        .limit(5)
        .expression_attribute_names("#a", "a");
    if small {
        expr_req = expr_req.expression_attribute_names("#b", "b");
    }
    let _ = expr_req.send().await;

    let mut batch_req = client.batch_get_item().request_items("orders", vec![1]);
    if small {
        batch_req = batch_req.request_items("orders", vec![1, 2]);
    }
    let _ = batch_req.send().await;

    let mut bounded = client.scan().table_name("orders").limit(10);
    if small {
        bounded = bounded.consistent_read(true);
    }
    let _ = bounded.send().await;

    let mut replaced = client.scan().table_name("orders");
    if small {
        replaced = client.query().table_name("orders");
    }
    let _ = replaced.send().await;
    Ok(())
}

async fn if_else_batch_tail_return(
    client: &Client,
    branch: bool,
) -> Result<Vec<u8>, String> {
    if branch {
        client
            .batch_get_item()
            .request_items("orders", vec![1])
            .send()
            .await
            .map_err(|e| e.to_string())
    } else {
        client
            .batch_get_item()
            .request_items("orders", vec![1])
            .send()
            .await
            .map_err(|e| e.to_string())
    }
}

mod orders {
    pub struct Repo {
        pub client: aws_sdk_dynamodb::Client,
    }

    impl Repo {
        pub async fn alias_scans(&self, swap: bool, other: billing::Repo) {
            let repo = self;
            let _ = repo.client.scan().table_name("orders").send().await;
            let mut alias = &repo;
            let _ = alias.client.scan().table_name("orders").send().await;
            alias = self;
            if swap {
                alias = self;
            }
            let _ = alias.client.scan().table_name("orders").send().await;
            let _ = other.client;
        }
    }

    pub async fn via_self_path(r: self::Repo) {
        let _ = r.client.scan().table_name("orders").send().await;
    }

    pub mod child {
        pub async fn via_super_path(r: super::Repo) {
            let _ = r.client.scan().table_name("orders").send().await;
        }
    }
}

mod billing {
    pub struct FakeClient;
    impl FakeClient {
        pub fn scan(&self) -> Self {
            Self
        }
        pub fn table_name(self, _: &str) -> Self {
            self
        }
        pub async fn send(self) {}
    }

    pub struct Repo {
        pub client: FakeClient,
    }

    pub async fn fake_scan(r: Repo) {
        let alias = r;
        alias.client.scan().table_name("orders").send().await;
    }
}

use orders::Repo as OrdersRepo;

async fn root_imported_repo_scan(r: OrdersRepo, b: crate::billing::Repo) {
    let _ = r.client.scan().table_name("orders").send().await;
    b.client.scan().table_name("orders").send().await;
}

use self::orders as storage;

async fn root_module_alias_scan(r: storage::Repo) {
    let _ = r.client.scan().table_name("orders").send().await;
}

async fn optional_filter_and_tx_and_discarded_if(client: &Client, flag: bool, branch: bool) -> Result<(), ()> {
    let mut q = client
        .query()
        .table_name("orders")
        .key_condition_expression("#key = :id")
        .expression_attribute_names("#key", "pk");
    if flag {
        q = q
            .filter_expression("#status = :s")
            .expression_attribute_names("#status", "status");
    }
    let _ = q.limit(1).send().await;

    let item_a = aws_sdk_dynamodb::types::TransactWriteItem::builder()
        .update(
            aws_sdk_dynamodb::types::Update::builder()
                .table_name("orders")
                .key("pk", aws_sdk_dynamodb::types::AttributeValue::S("A".into()))
                .build(),
        )
        .build();
    let item_b = aws_sdk_dynamodb::types::TransactWriteItem::builder()
        .update(
            aws_sdk_dynamodb::types::Update::builder()
                .table_name("orders")
                .key("pk", aws_sdk_dynamodb::types::AttributeValue::S("B".into()))
                .build(),
        )
        .build();
    let item_c = aws_sdk_dynamodb::types::TransactWriteItem::builder()
        .update(
            aws_sdk_dynamodb::types::Update::builder()
                .table_name("orders")
                .key("pk", aws_sdk_dynamodb::types::AttributeValue::S("C".into()))
                .build(),
        )
        .build();
    let mut tx = client.transact_write_items().transact_items(item_a.clone());
    if branch {
        tx = tx.set_transact_items(Some(vec![item_b]));
    } else {
        tx = tx.set_transact_items(Some(vec![item_c]));
    }
    tx = tx.transact_items(item_a);
    let _ = tx.send().await;

    let mut multi_scan = client.scan().table_name("orders").limit(5);
    if flag {
        multi_scan = multi_scan.table_name("archived_orders");
    }
    let _ = multi_scan.send().await;

    let _ = if branch {
        client
            .batch_get_item()
            .request_items("orders", vec![1])
            .send()
            .await
            .map_err(|_| ())
    } else {
        return Ok(());
    };
    Ok(())
}

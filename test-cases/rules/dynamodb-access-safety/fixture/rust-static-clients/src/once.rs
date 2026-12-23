use aws_sdk_dynamodb::{types::AttributeValue, Client};
use std::sync::OnceLock;

static ONCE: OnceLock<Client> = OnceLock::new();
static TOKIO: tokio::sync::OnceCell<Client> = tokio::sync::OnceCell::const_new();
static CELL: once_cell::sync::OnceCell<Client> = once_cell::sync::OnceCell::new();

pub async fn unwrapped() {
    let _ = ONCE.get().unwrap().get_item().table_name("t").key("pk", AttributeValue::S("a".into())).send().await; // get
    let _ = ONCE.get().unwrap().scan().table_name("t").send().await; // scan
    let _ = ONCE.get().expect("initialised at start").scan().table_name("t").send().await; // scan
    let _ = ONCE.get().unwrap().clone().scan().table_name("t").send().await; // scan
    let _ = (&ONCE).get().unwrap().scan().table_name("t").send().await; // scan
    let _ = CELL.get().unwrap().scan().table_name("t").send().await; // scan
    let _ = TOKIO.get().unwrap().scan().table_name("t").send().await; // scan
}

pub async fn initialised() {
    let _ = ONCE.get_or_init(build).get_item().table_name("t").key("pk", AttributeValue::S("a".into())).send().await; // get
    let _ = ONCE.get_or_init(build).scan().table_name("t").send().await; // scan
    let _ = CELL.get_or_init(build).scan().table_name("t").send().await; // scan
    let _ = TOKIO.get_or_init(|| async { build() }).await.scan().table_name("t").send().await; // scan
}

pub async fn bound_first() {
    let client = ONCE.get().unwrap();
    let _ = client.get_item().table_name("t").key("pk", AttributeValue::S("a".into())).send().await; // get
    let _ = client.scan().table_name("t").send().await; // scan
    let initialised = TOKIO.get_or_init(|| async { build() }).await;
    let _ = initialised.scan().table_name("t").send().await; // scan
}

pub async fn if_let() {
    if let Some(client) = ONCE.get() {
        let _ = client.get_item().table_name("t").key("pk", AttributeValue::S("a".into())).send().await; // get
        let _ = client.scan().table_name("t").send().await; // scan
    }
}

mod imported_cells {
    use aws_sdk_dynamodb::Client;
    use tokio::sync::OnceCell;

    static CELL: OnceCell<Client> = OnceCell::const_new();

    pub async fn read() {
        let _ = CELL.get().unwrap().scan().table_name("t").send().await; // scan
    }
}

mod globbed_cells {
    use aws_sdk_dynamodb::Client;
    use once_cell::sync::*;
    use std::sync;

    static CELL: OnceCell<Client> = OnceCell::new();
    static QUALIFIED: sync::OnceLock<Client> = sync::OnceLock::new();

    pub async fn read() {
        let _ = CELL.get().unwrap().scan().table_name("t").send().await; // scan
        let _ = QUALIFIED.get().unwrap().scan().table_name("t").send().await; // scan
    }
}

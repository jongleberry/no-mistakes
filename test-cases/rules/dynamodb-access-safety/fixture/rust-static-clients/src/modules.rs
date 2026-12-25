use aws_sdk_dynamodb::*;
use std::sync::*;

mod db {
    use aws_sdk_dynamodb::Client;
    use std::sync::LazyLock;

    pub static INNER: LazyLock<Client> = LazyLock::new(build);
    pub fn inner() -> &'static Client { &INNER }
}

use db::{inner, INNER as IMPORTED};

static GLOBBED: LazyLock<Client> = LazyLock::new(build);
static ONCE: OnceLock<Client> = OnceLock::new();

pub async fn through_modules() {
    let _ = db::INNER.scan().table_name("t").send().await; // scan
    let _ = db::inner().scan().table_name("t").send().await; // scan
    let _ = IMPORTED.scan().table_name("t").send().await; // scan
    let _ = inner().scan().table_name("t").send().await; // scan
    let _ = GLOBBED.scan().table_name("t").send().await; // scan
    let _ = ONCE.get().unwrap().scan().table_name("t").send().await; // scan
}

mod child {
    use super::*;

    pub async fn through_glob() {
        let _ = GLOBBED.get_item().table_name("t").key("pk", AttributeValue::S("a".into())).send().await; // get
        let _ = GLOBBED.scan().table_name("t").send().await; // scan
        let _ = super::GLOBBED.scan().table_name("t").send().await; // scan
        let _ = IMPORTED.scan().table_name("t").send().await; // scan
    }
}

pub async fn block_import() {
    use db::INNER as LOCAL_NAME;
    let _ = LOCAL_NAME.scan().table_name("t").send().await; // scan
}

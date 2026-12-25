use aws_sdk_dynamodb as ddb;
use aws_sdk_dynamodb::{types::AttributeValue, Client, Client as Db};
use std::sync::{Arc, LazyLock, LazyLock as Shared};

static LAZY: LazyLock<Client> = LazyLock::new(|| Client::from_conf(todo!()));
pub static FULL: std::sync::LazyLock<aws_sdk_dynamodb::Client> = std::sync::LazyLock::new(build);
static RENAMED: Shared<Db> = Shared::new(build);
static ALIASED: LazyLock<ddb::Client> = LazyLock::new(build);
static TYPED_INIT: LazyLock<Client, fn() -> Client> = LazyLock::new(build);
static BORROWED: &'static Client = &LAZY;
static LAZY_BORROWED: LazyLock<&'static Client> = LazyLock::new(|| &LAZY);

pub async fn deref_calls() {
    let _ = LAZY.get_item().table_name("t").key("pk", AttributeValue::S("a".into())).send().await; // get
    let _ = LAZY.scan().table_name("t").send().await; // scan
    let _ = FULL.get_item().table_name("t").key("pk", AttributeValue::S("a".into())).send().await; // get
    let _ = RENAMED.scan().table_name("t").send().await; // scan
    let _ = ALIASED.scan().table_name("t").send().await; // scan
    let _ = TYPED_INIT.scan().table_name("t").send().await; // scan
    let _ = BORROWED.scan().table_name("t").send().await; // scan
    let _ = LAZY_BORROWED.scan().table_name("t").send().await; // scan
    let _ = (*LAZY).scan().table_name("t").send().await; // scan
    let _ = (&*LAZY).scan().table_name("t").send().await; // scan
    let _ = LAZY.clone().scan().table_name("t").send().await; // scan
    let _ = self::LAZY.scan().table_name("t").send().await; // scan
}

pub async fn bound_first() {
    let annotated: &Client = &LAZY;
    let inferred = &*LAZY;
    let borrowed = &LAZY;
    let cloned = LAZY.clone();
    let _ = annotated.get_item().table_name("t").key("pk", AttributeValue::S("a".into())).send().await; // get
    let _ = inferred.scan().table_name("t").send().await; // scan
    let _ = borrowed.scan().table_name("t").send().await; // scan
    let _ = cloned.scan().table_name("t").send().await; // scan
}

pub async fn saved_builder() {
    let request = LAZY.scan().table_name("t"); // scan
    let _ = request.send().await;
}

pub async fn closure() {
    let _run = || async {
        let _ = LAZY.scan().table_name("t").send().await; // scan
    };
}

pub struct Repository;

impl Repository {
    pub async fn read(&self) {
        let _ = LAZY.get_item().table_name("t").key("pk", AttributeValue::S("a".into())).send().await; // get
        let _ = LAZY.scan().table_name("t").send().await; // scan
    }
}

pub async fn block_local() {
    static LOCAL: LazyLock<Client> = LazyLock::new(build);
    let _ = LOCAL.scan().table_name("t").send().await; // scan
    {
        let _ = LOCAL.get_item().table_name("t").key("pk", AttributeValue::S("a".into())).send().await; // get
    }
}

pub async fn declared_later() {
    let _ = LATER.scan().table_name("t").send().await; // scan
    static LATER: LazyLock<Client> = LazyLock::new(build);
}

// A function that reads through the static is a wrapper, like one that takes
// the client as a parameter: its callers are judged too.
pub async fn archive_all() {
    let _ = LAZY.scan().table_name("t").send().await; // scan
}

pub async fn nightly() {
    archive_all().await; // scan
}

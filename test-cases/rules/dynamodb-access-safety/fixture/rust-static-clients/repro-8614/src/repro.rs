use aws_sdk_dynamodb::{Client, types::AttributeValue};
use std::sync::{LazyLock, OnceLock};
static LAZY: LazyLock<Client> = LazyLock::new(|| Client::from_conf(todo!()));
static ONCE: OnceLock<Client> = OnceLock::new();

pub async fn a() { let _ = LAZY.get_item().table_name("t").key("pk", AttributeValue::S("a".into())).send().await; }
pub async fn b() { let c: &Client = &LAZY; let _ = c.get_item().table_name("t").key("pk", AttributeValue::S("a".into())).send().await; }
pub async fn c() { let c = ONCE.get().unwrap(); let _ = c.get_item().table_name("t").key("pk", AttributeValue::S("a".into())).send().await; }
pub fn client() -> &'static Client { &LAZY }
pub async fn d() { let _ = client().get_item().table_name("t").key("pk", AttributeValue::S("a".into())).send().await; }
pub async fn scan() { let _ = client().scan().table_name("t").send().await; }

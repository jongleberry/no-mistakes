use aws_sdk_dynamodb::{types::AttributeValue, Client};
use std::sync::LazyLock;

static LAZY: LazyLock<Client> = LazyLock::new(build);

pub fn client() -> &'static Client { &LAZY }
pub fn borrowed<'a>(holder: &'a Holder) -> &'a Client { &holder.0 }
pub fn owned() -> Client { build() }
pub fn qualified() -> &'static aws_sdk_dynamodb::Client { &LAZY }
pub async fn connected() -> &'static Client { &LAZY }

pub async fn accessors(holder: &Holder) {
    let _ = client().get_item().table_name("t").key("pk", AttributeValue::S("a".into())).send().await; // get
    let _ = client().scan().table_name("t").send().await; // scan
    let _ = borrowed(holder).scan().table_name("t").send().await; // scan
    let _ = owned().scan().table_name("t").send().await; // scan
    let _ = qualified().scan().table_name("t").send().await; // scan
    let _ = connected().await.scan().table_name("t").send().await; // scan
    let _ = client().clone().scan().table_name("t").send().await; // scan
    let _ = self::client().scan().table_name("t").send().await; // scan
    let client = client();
    let _ = client.get_item().table_name("t").key("pk", AttributeValue::S("a".into())).send().await; // get
    let _ = client.scan().table_name("t").send().await; // scan
}

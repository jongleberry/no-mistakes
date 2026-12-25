use reqwest::Client;
use std::sync::{LazyLock, OnceLock};

static HTTP: LazyLock<Client> = LazyLock::new(Client::new);
static ONCE: OnceLock<Client> = OnceLock::new();
fn http() -> &'static Client { &HTTP }

pub async fn not_dynamodb() {
    let _ = HTTP.scan().table_name("t").send().await; // unresolved
    let _ = ONCE.get().unwrap().scan().table_name("t").send().await; // unresolved
    let _ = http().scan().table_name("t").send().await; // unresolved
}

mod local_type {
    use std::sync::LazyLock;
    pub struct Client;
    static OWN: LazyLock<Client> = LazyLock::new(|| Client);
    pub async fn own() {
        let _ = OWN.scan().table_name("t").send().await; // unresolved
    }
}

mod local_container {
    use aws_sdk_dynamodb::Client;
    use crate::sync::LazyLock;
    static CUSTOM: LazyLock<Client> = LazyLock::new(build);
    pub async fn custom() {
        let _ = CUSTOM.scan().table_name("t").send().await; // unresolved
    }
}

mod explicit_wins {
    use aws_sdk_dynamodb::*;
    use reqwest::Client;
    static HTTP: &Client = &super::HTTP;
    pub async fn explicit() {
        let _ = HTTP.scan().table_name("t").send().await; // unresolved
    }
}

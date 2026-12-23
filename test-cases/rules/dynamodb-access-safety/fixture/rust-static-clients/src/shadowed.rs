use aws_sdk_dynamodb::Client;
use std::sync::LazyLock;

static LAZY: LazyLock<Client> = LazyLock::new(build);
fn client() -> &'static Client { &LAZY }

pub async fn by_parameter(LAZY: Other, client: fn() -> Other) {
    let _ = LAZY.scan().table_name("t").send().await; // unresolved
    let _ = client().scan().table_name("t").send().await; // unresolved
}

pub async fn by_let() {
    let LAZY = other();
    let client = || other();
    let _ = LAZY.scan().table_name("t").send().await; // unresolved
    let _ = client().scan().table_name("t").send().await; // unresolved
}

pub async fn by_patterns(items: Vec<Other>, one: Option<Other>, two: [Other; 1]) {
    for LAZY in items {
        let _ = LAZY.scan().table_name("t").send().await; // unresolved
    }
    if let Some(LAZY) = one {
        let _ = LAZY.scan().table_name("t").send().await; // unresolved
    }
    if ready() && let Some(LAZY) = one {
        let _ = LAZY.scan().table_name("t").send().await; // unresolved
    }
    while let Some(LAZY) = one {
        let _ = LAZY.scan().table_name("t").send().await; // unresolved
    }
    match one {
        Some(LAZY) => {
            let _ = LAZY.scan().table_name("t").send().await; // unresolved
        }
        None => {}
    }
    let [LAZY] = two;
    let _ = LAZY.scan().table_name("t").send().await; // unresolved
}

pub async fn by_closure() {
    let _run = |LAZY: Other| async move {
        let _ = LAZY.scan().table_name("t").send().await; // unresolved
    };
}

pub async fn by_block_static() {
    static LAZY: LazyLock<Other> = LazyLock::new(other);
    let _ = LAZY.scan().table_name("t").send().await; // unresolved
}

pub async fn by_block_function() {
    fn client() -> Other { other() }
    let _ = client().scan().table_name("t").send().await; // unresolved
}

pub async fn by_block_import() {
    use elsewhere::LAZY;
    let _ = LAZY.scan().table_name("t").send().await; // unresolved
}

pub async fn by_block_glob() {
    use elsewhere::*;
    let _ = LAZY.scan().table_name("t").send().await; // unresolved
}

pub async fn by_block_macro() {
    lazy_static::lazy_static! {
        static ref LAZY: Other = other();
    }
    let _ = LAZY.scan().table_name("t").send().await; // unresolved
}

trait Reads {
    async fn by_trait_parameter(client: fn() -> Other) {
        let _ = client().scan().table_name("t").send().await; // unresolved
    }
}

mod own_names {
    use super::*;
    static LAZY: LazyLock<Other> = LazyLock::new(other);
    pub async fn own() {
        let _ = LAZY.scan().table_name("t").send().await; // unresolved
    }
}

pub async fn still_the_static() {
    {
        let LAZY = other();
        let _ = LAZY.scan().table_name("t").send().await; // unresolved
    }
    let _ = LAZY.scan().table_name("t").send().await; // scan
    let _ = client().scan().table_name("t").send().await; // scan
}

use aws_sdk_dynamodb::Client;

async fn replaced(client: &Client) {
    let mut q = client.query().table_name("orders").index_name("byDate");
    let mut pending: std::pin::Pin<Box<dyn std::future::Future<Output = ()> + '_>> = Box::pin(async { q = client.query().table_name("orders").index_name("legacy"); });
    { pending = Box::pin(async {}); }
    pending.await;
    q.send().await;
}

async fn shadow(client: &Client) {
    let mut q = client.query().table_name("orders").index_name("byDate");
    let pending = async { q = client.query().table_name("orders").index_name("legacy"); };
    {
        let q = client.query().table_name("orders").index_name("byDate");
        pending.await;
        q.send().await;
    }
    q.send().await;
}

async fn dropped(client: &Client) {
    let mut q = client.query().table_name("orders").index_name("byDate");
    drop(async { q = client.query().table_name("orders").index_name("legacy"); });
    q.send().await;
}

async fn polled(client: &Client) {
    let mut q = client.query().table_name("orders").index_name("byDate");
    let pending = async { q = client.query().table_name("orders").index_name("legacy"); };
    pending.await;
    q.send().await;
}

async fn carried(client: &Client) {
    let mut q = client.query().table_name("orders").index_name("byDate");
    let mut first = true;
    loop {
        if !first { break; }
        q = client.query().table_name("orders").index_name("byDate").consistent_read(true);
        first = false;
    }
    q.send().await;
}

async fn immediate(client: &Client) {
    let mut q = client.query().table_name("orders").index_name("byDate");
    async { q = client.query().table_name("orders").index_name("legacy"); }.await;
    q.send().await;
}

async fn maybe_replaced(client: &Client, cancel: bool) {
    let mut q = client.query().table_name("orders").index_name("byDate");
    let mut pending: std::pin::Pin<Box<dyn std::future::Future<Output = ()> + '_>> = Box::pin(async { q = client.query().table_name("orders").index_name("legacy"); });
    if cancel { pending = Box::pin(async {}); }
    pending.await;
    q.send().await;
}

async fn opaque_error(client: &Client, replace: bool) {
    let mut q = client.query().table_name("orders").index_name("legacy");
    let mut pending: std::pin::Pin<Box<dyn std::future::Future<Output = Result<(), ()>>>> =
        Box::pin(std::future::ready(Err(())));
    if replace { pending = Box::pin(async { Ok(()) }); }
    let _ = async {
        pending.await?;
        q = client.query().table_name("orders").index_name("byDate");
        Ok::<(), ()>(())
    }.await;
    q.send().await;
}

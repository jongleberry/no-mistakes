use crate::local::make_client;

async fn check() {
    make_client().scan().table_name("orders").send().await;
}

async fn stored() {
    let builder = make_client().scan().table_name("orders");
    builder.send().await;
}

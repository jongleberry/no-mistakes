use aws_sdk_dynamodb::Client;
pub async fn shutdown(client: &Client, mut shutdown: tokio::sync::mpsc::Receiver<()>) {
    loop { tokio::select! { _ = shutdown.recv() => break, } }
    client.scan().table_name("orders").send().await;
}
pub async fn forever(client: &Client) {
    loop { continue; }
    client.scan().table_name("orders").send().await;
}
pub async fn conditions(client: &Client, flag: bool) {
    let mut q = client.query().table_name("orders").index_name("byStatus").key_condition_expression("pk = :p").consistent_read(false);
    while { q = q.consistent_read(true); flag } { return; }
    q.send().await;

    let mut q = client.query().table_name("orders").index_name("byStatus").key_condition_expression("pk = :p").consistent_read(false);
    while { q = q.consistent_read(false); flag } { q = q.consistent_read(true); continue; }
    q.send().await;

    let mut q = client.query().table_name("orders").index_name("byStatus").key_condition_expression("pk = :p").consistent_read(false);
    while { q = q.consistent_read(false); flag } { q = q.consistent_read(true); break; }
    q.send().await;
}

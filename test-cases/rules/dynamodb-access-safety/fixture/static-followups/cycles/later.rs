pub async fn later(client: &aws_sdk_dynamodb::Client) {
    let mut q = client.query().table_name("orders").index_name("byStatus").key_condition_expression("pk = :p").consistent_read(true);
    loop {
        std::println!("preparing");
        q = q.consistent_read(false);
        break;
    }
    q.send().await;

    let mut q = client.query().table_name("orders").index_name("byStatus").key_condition_expression("pk = :p").consistent_read(false);
    let mut done = false;
    'retry: while {
        if done { break 'retry; }
        q = q.consistent_read(false);
        true
    } {
        q = q.consistent_read(true);
        done = true;
    }
    q.send().await;

    let mut q = client.query().table_name("orders").index_name("byStatus").key_condition_expression("pk = :p").consistent_read(false);
    let mut done = false;
    while true {
        if done { break; }
        q = q.consistent_read(true);
        done = true;
    }
    q.send().await;
}

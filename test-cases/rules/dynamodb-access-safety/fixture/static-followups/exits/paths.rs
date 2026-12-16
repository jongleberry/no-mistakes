pub async fn exits(client: &aws_sdk_dynamodb::Client, flag: bool) {
    let mut q = client.query().table_name("orders").key_condition_expression("pk = :p").index_name("byStatus").consistent_read(true);
    loop { q = q.consistent_read(false); break; }
    q.send().await;

    let mut q = client.query().table_name("orders").key_condition_expression("pk = :p").index_name("byDate");
    loop {
        q = q.index_name("legacy");
        if flag { break; }
        q = q.index_name("byDate");
        break;
    }
    q.send().await;

    let mut q = client.query().table_name("orders").key_condition_expression("pk = :p").index_name("legacy");
    'outer: loop {
        q = q.index_name("byDate");
        loop { if flag { break 'outer; } break; }
        break;
    }
    q.send().await;
}

pub async fn conditions(client: &aws_sdk_dynamodb::Client, flag: bool) {
    let mut q = client.query().table_name("orders").key_condition_expression("pk = :p").index_name("byDate");
    if { q = q.index_name("legacy"); flag } {} else { q.send().await; }
    let mut q = client.query().table_name("orders").key_condition_expression("pk = :p").index_name("legacy");
    if { q = q.index_name("byDate"); flag } {} else { q.send().await; }
}

pub async fn futures(client: &aws_sdk_dynamodb::Client, flag: bool) {
    let mut q = client.query().table_name("orders").key_condition_expression("pk = :p").index_name("legacy");
    {
        let pending = async { q = client.query().table_name("orders").key_condition_expression("pk = :p").index_name("byDate"); };
        if flag { pending.await; }
    }
    q.send().await;

    let mut q = client.query().table_name("orders").key_condition_expression("pk = :p").index_name("legacy");
    async { q = client.query().table_name("orders").key_condition_expression("pk = :p").index_name("byDate"); }.await;
    q.send().await;
}

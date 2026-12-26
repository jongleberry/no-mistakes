use aws_sdk_dynamodb::Client;

pub async fn match_value(client: &Client, filter: Option<String>) {
    let q = client.query().table_name("orders").key_condition_expression("pk = :pk");
    let q = match filter {
        Some(f) => q.filter_expression(f),
        None => q,
    };
    let _ = q.send().await;
}

pub async fn if_let_value(client: &Client, filter: Option<String>) {
    let q = client.query().table_name("orders").key_condition_expression("pk = :pk");
    let q = if let Some(f) = filter { q.filter_expression(f) } else { q };
    let _ = q.send().await;
}

pub async fn assigned_value(client: &Client, open: bool) {
    let mut q = client.query().table_name("orders").key_condition_expression("pk = :pk");
    q = if open { q.filter_expression("active = :yes") } else { q };
    let _ = q.send().await;
}

pub async fn block_value(client: &Client, filter: Option<String>) {
    let q = client.query().table_name("orders").key_condition_expression("pk = :pk");
    let q = match filter {
        Some(f) => {
            let text = f.trim().to_owned();
            q.filter_expression(text)
        }
        None => q,
    };
    let _ = q.send().await;
}

pub async fn else_if_value(client: &Client, open: bool, late: bool) {
    let q = client.query().table_name("orders").key_condition_expression("pk = :pk");
    let q = if open {
        q.limit(10)
    } else if late {
        q.filter_expression("due < :now")
    } else {
        q
    };
    let _ = q.send().await;
}

pub async fn returning_arm(client: &Client, filter: Option<String>) {
    let q = client.query().table_name("orders").key_condition_expression("pk = :pk");
    let q = match filter {
        Some(f) => q.filter_expression(f),
        None => return,
    };
    let _ = q.send().await;
}

pub async fn clean_match_limit(client: &Client, limit: Option<i32>) {
    let q = client.query().table_name("orders").key_condition_expression("pk = :pk");
    let q = match limit {
        Some(n) => q.limit(n),
        None => q,
    };
    let _ = q.send().await;
}

pub async fn clean_match_sort_key(client: &Client, filter: Option<String>) {
    let q = client.query().table_name("orders").key_condition_expression("pk = :pk AND sk > :sk");
    let q = match filter {
        Some(f) => q.filter_expression(f),
        None => q,
    };
    let _ = q.send().await;
}

pub async fn clean_sort_key_with_filter(client: &Client, filter: Option<String>) {
    let q = client.query().table_name("orders").key_condition_expression("pk = :pk");
    let q = if let Some(f) = filter {
        q.key_condition_expression("pk = :pk AND sk > :sk").filter_expression(f)
    } else {
        q
    };
    let _ = q.send().await;
}

pub async fn clean_removed(client: &Client, filter: String, all: bool) {
    let q = client.query().table_name("orders").key_condition_expression("pk = :pk").filter_expression(filter);
    let q = if all { q.set_filter_expression(None) } else { return };
    let _ = q.send().await;
}

pub async fn clean_unknown_arm(client: &Client, other: Builder, on: bool) {
    let q = client.query().table_name("orders").key_condition_expression("pk = :pk");
    let q = if on { other.build() } else { q };
    let _ = q.send().await;
}

pub async fn scan_value(client: &Client, limit: Option<i32>) {
    let q = client.scan().table_name("orders");
    let q = match limit {
        Some(n) => q.limit(n),
        None => q,
    };
    let _ = q.send().await;
}

pub async fn panicking_arm(client: &Client, filter: Option<String>) {
    let q = client.query().table_name("orders").key_condition_expression("pk = :pk");
    let q = match filter {
        Some(f) => q.filter_expression(f),
        None => unreachable!("the caller checks it"),
    };
    let _ = q.send().await;
}

pub async fn panicking_block(client: &Client, filter: Option<String>) {
    let q = client.query().table_name("orders").key_condition_expression("pk = :pk");
    let q = if let Some(f) = filter {
        q.filter_expression(f)
    } else {
        panic!("no filter")
    };
    let _ = q.send().await;
}

pub async fn clean_unknown_macro(client: &Client, filter: Option<String>) {
    let q = client.query().table_name("orders").key_condition_expression("pk = :pk");
    let q = if let Some(f) = filter { q.filter_expression(f) } else { build_query!(q) };
    let _ = q.send().await;
}

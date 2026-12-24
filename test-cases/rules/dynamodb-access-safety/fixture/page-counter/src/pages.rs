async fn counted(client: &aws_sdk_dynamodb::Client, mut cursor: Cursor) -> Cursor {
    let mut pages_read = 0;
    while cursor.is_some() && pages_read < 5 {
        let page = client.query().table_name("orders").key_condition_expression("pk = :pk").set_exclusive_start_key(cursor).send().await.unwrap();
        cursor = page.last_evaluated_key().cloned();
        pages_read += 1;
    }
    cursor
}

async fn stopped(client: &aws_sdk_dynamodb::Client, mut cursor: Cursor) -> Cursor {
    let mut requests = 0;
    while cursor.is_some() {
        let page = client.query().table_name("orders").key_condition_expression("pk = :pk").set_exclusive_start_key(cursor).send().await.unwrap();
        cursor = page.last_evaluated_key().cloned();
        requests += 1;
        if requests >= 5 { break; }
    }
    cursor
}

async fn never_grows(client: &aws_sdk_dynamodb::Client, mut cursor: Cursor) -> Cursor {
    let pages_read = 0;
    while cursor.is_some() && pages_read < 5 {
        let page = client.query().table_name("orders").key_condition_expression("pk = :pk").set_exclusive_start_key(cursor).send().await.unwrap();
        cursor = page.last_evaluated_key().cloned();
    }
    cursor
}

async fn reset(client: &aws_sdk_dynamodb::Client, mut cursor: Cursor) -> Cursor {
    let mut pages_read = 0;
    while cursor.is_some() && pages_read < 5 {
        let page = client.query().table_name("orders").key_condition_expression("pk = :pk").set_exclusive_start_key(cursor).send().await.unwrap();
        cursor = page.last_evaluated_key().cloned();
        pages_read += 1;
        if page.items().is_empty() { pages_read = 0; }
    }
    cursor
}

async fn limit_moves(client: &aws_sdk_dynamodb::Client, mut cursor: Cursor) -> Cursor {
    let mut offset = 0;
    let mut total = 1;
    while cursor.is_some() && offset < total {
        let page = client.query().table_name("orders").key_condition_expression("pk = :pk").set_exclusive_start_key(cursor).send().await.unwrap();
        cursor = page.last_evaluated_key().cloned();
        offset += 1;
        total = offset + 1;
    }
    cursor
}

async fn limit_read_from_page(client: &aws_sdk_dynamodb::Client, mut cursor: Cursor) -> Cursor {
    let mut n = 0;
    while cursor.is_some() {
        let page = client.query().table_name("orders").key_condition_expression("pk = :pk").set_exclusive_start_key(cursor).send().await.unwrap();
        cursor = page.last_evaluated_key().cloned();
        let total = page.count();
        n += 1;
        if n >= total { break; }
    }
    cursor
}

async fn limit_from_caller(client: &aws_sdk_dynamodb::Client, mut cursor: Cursor, max_pages: usize) -> Cursor {
    let mut n = 0;
    while cursor.is_some() && n < max_pages {
        let page = client.query().table_name("orders").key_condition_expression("pk = :pk").set_exclusive_start_key(cursor).send().await.unwrap();
        cursor = page.last_evaluated_key().cloned();
        n += 1;
    }
    cursor
}

async fn limit_from_constant(client: &aws_sdk_dynamodb::Client, mut cursor: Cursor) -> Cursor {
    let mut n = 0;
    while cursor.is_some() && n < limits::MAX_PAGES {
        let page = client.query().table_name("orders").key_condition_expression("pk = :pk").set_exclusive_start_key(cursor).send().await.unwrap();
        cursor = page.last_evaluated_key().cloned();
        n += 1;
    }
    cursor
}

async fn typed_limit_read_from_page(client: &aws_sdk_dynamodb::Client, mut cursor: Cursor) -> Cursor {
    let mut n = 0;
    while cursor.is_some() {
        let page = client.query().table_name("orders").key_condition_expression("pk = :pk").set_exclusive_start_key(cursor).send().await.unwrap();
        cursor = page.last_evaluated_key().cloned();
        let total: i32 = page.count();
        n += 1;
        if n >= total { break; }
    }
    cursor
}

async fn typed_page_without_limit(client: &aws_sdk_dynamodb::Client, mut cursor: Cursor) -> Cursor {
    while cursor.is_some() {
        let page: QueryOutput = client.query().table_name("orders").key_condition_expression("pk = :pk").set_exclusive_start_key(cursor).send().await.unwrap();
        cursor = page.last_evaluated_key().cloned();
    }
    cursor
}

async fn typed_counter(client: &aws_sdk_dynamodb::Client, mut cursor: Cursor) -> Cursor {
    let mut n: usize = 0;
    while cursor.is_some() && n < 5 {
        let page: QueryOutput = client.query().table_name("orders").key_condition_expression("pk = :pk").set_exclusive_start_key(cursor).send().await.unwrap();
        cursor = page.last_evaluated_key().cloned();
        n += 1;
    }
    cursor
}

async fn counter_reset_in_closure(client: &aws_sdk_dynamodb::Client, mut cursor: Cursor) -> Cursor {
    let mut n = 0;
    while cursor.is_some() && n < 5 {
        let page = client.query().table_name("orders").key_condition_expression("pk = :pk").set_exclusive_start_key(cursor).send().await.unwrap();
        cursor = page.last_evaluated_key().cloned();
        n += 1;
        page.items().iter().for_each(|item| { if restart(item) { n = 0; } });
    }
    cursor
}

async fn limit_raised_in_closure(client: &aws_sdk_dynamodb::Client, mut cursor: Cursor, mut total: usize) -> Cursor {
    let mut n = 0;
    while cursor.is_some() && n < total {
        let page = client.query().table_name("orders").key_condition_expression("pk = :pk").set_exclusive_start_key(cursor).send().await.unwrap();
        cursor = page.last_evaluated_key().cloned();
        n += 1;
        page.items().iter().for_each(|_| total += 1);
    }
    cursor
}

async fn limit_raised_in_closure_of_inner_loop(client: &aws_sdk_dynamodb::Client, mut cursor: Cursor, mut total: usize) -> Cursor {
    let mut n = 0;
    while cursor.is_some() && n < total {
        let page = client.query().table_name("orders").key_condition_expression("pk = :pk").set_exclusive_start_key(cursor).send().await.unwrap();
        cursor = page.last_evaluated_key().cloned();
        n += 1;
        for item in page.items() {
            tags(item).for_each(|tag| { total += tag; });
        }
    }
    cursor
}

async fn same_names_local_to_closure(client: &aws_sdk_dynamodb::Client, mut cursor: Cursor, max: usize) -> Cursor {
    let mut n = 0;
    while cursor.is_some() && n < max {
        let page = client.query().table_name("orders").key_condition_expression("pk = :pk").set_exclusive_start_key(cursor).send().await.unwrap();
        cursor = page.last_evaluated_key().cloned();
        n += 1;
        report(page.items().iter().fold(0, |mut max, item| {
            let mut n = 0;
            n += size(item);
            max = n.max(max);
            max
        }));
    }
    cursor
}

async fn limit_from_tuple(client: &aws_sdk_dynamodb::Client, mut cursor: Cursor) -> Cursor {
    let mut n = 0;
    while cursor.is_some() {
        let page = client.query().table_name("orders").key_condition_expression("pk = :pk").set_exclusive_start_key(cursor).send().await.unwrap();
        cursor = page.last_evaluated_key().cloned();
        n += 1;
        let (total, _) = split(&page);
        if n >= total { break; }
    }
    cursor
}

async fn limit_from_struct(client: &aws_sdk_dynamodb::Client, mut cursor: Cursor) -> Cursor {
    let mut n = 0;
    while cursor.is_some() {
        let page = client.query().table_name("orders").key_condition_expression("pk = :pk").set_exclusive_start_key(cursor).send().await.unwrap();
        cursor = page.last_evaluated_key().cloned();
        n += 1;
        let Info { total, .. } = info(&page);
        if n >= total { break; }
    }
    cursor
}

async fn limit_assigned_by_tuple(client: &aws_sdk_dynamodb::Client, mut cursor: Cursor, mut total: usize) -> Cursor {
    let mut n = 0;
    let mut seen = 0;
    while cursor.is_some() && n < total {
        let page = client.query().table_name("orders").key_condition_expression("pk = :pk").set_exclusive_start_key(cursor).send().await.unwrap();
        cursor = page.last_evaluated_key().cloned();
        n += 1;
        (seen, total) = advance(seen, total);
    }
    cursor
}

async fn limit_assigned_by_struct(client: &aws_sdk_dynamodb::Client, mut cursor: Cursor, mut total: usize) -> Cursor {
    let mut n = 0;
    while cursor.is_some() && n < total {
        let page = client.query().table_name("orders").key_condition_expression("pk = :pk").set_exclusive_start_key(cursor).send().await.unwrap();
        cursor = page.last_evaluated_key().cloned();
        n += 1;
        Info { counts: Counts([total, ..]), .. } = info(&page);
    }
    cursor
}

async fn other_names_from_pattern(client: &aws_sdk_dynamodb::Client, mut cursor: Cursor, max: usize) -> Cursor {
    let mut n = 0;
    let mut last = 0;
    while cursor.is_some() && n < max {
        let page = client.query().table_name("orders").key_condition_expression("pk = :pk").set_exclusive_start_key(cursor).send().await.unwrap();
        cursor = page.last_evaluated_key().cloned();
        n += 1;
        let (size, Info { max: largest, .. }) = split(&page);
        (last, _) = (size + largest, max);
    }
    cursor
}

async fn typed_response_outside_a_loop(client: &aws_sdk_dynamodb::Client) {
    let page: QueryOutput = client.query().table_name("orders").key_condition_expression("pk = :pk").send().await.unwrap();
    for item in page.items() { handle(item); }
}

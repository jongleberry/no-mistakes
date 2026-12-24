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

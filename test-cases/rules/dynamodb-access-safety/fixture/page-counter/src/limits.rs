async fn raised_in_bare_loop(client: &aws_sdk_dynamodb::Client, mut cursor: Cursor, mut total: usize) -> Cursor {
    let mut n = 0;
    while cursor.is_some() && n < total {
        let page = client.query().table_name("orders").key_condition_expression("pk = :pk").set_exclusive_start_key(cursor).send().await.unwrap();
        cursor = page.last_evaluated_key().cloned();
        n += 1;
        loop {
            total += 1;
            if done() { break; }
        }
    }
    cursor
}

async fn raised_before_break_of_bare_loop(client: &aws_sdk_dynamodb::Client, mut cursor: Cursor, mut total: usize) -> Cursor {
    let mut n = 0;
    while cursor.is_some() && n < total {
        let page = client.query().table_name("orders").key_condition_expression("pk = :pk").set_exclusive_start_key(cursor).send().await.unwrap();
        cursor = page.last_evaluated_key().cloned();
        n += 1;
        loop {
            if done() {
                total += 1;
                break;
            }
        }
    }
    cursor
}

async fn raised_in_closure_of_bare_loop(client: &aws_sdk_dynamodb::Client, mut cursor: Cursor, mut total: usize) -> Cursor {
    let mut n = 0;
    while cursor.is_some() && n < total {
        let page = client.query().table_name("orders").key_condition_expression("pk = :pk").set_exclusive_start_key(cursor).send().await.unwrap();
        cursor = page.last_evaluated_key().cloned();
        n += 1;
        loop {
            page.items().iter().for_each(|_| total += 1);
            if done() { break; }
        }
    }
    cursor
}

async fn set_by_pattern_in_bare_loop(client: &aws_sdk_dynamodb::Client, mut cursor: Cursor, mut total: usize) -> Cursor {
    let mut n = 0;
    while cursor.is_some() && n < total {
        let page = client.query().table_name("orders").key_condition_expression("pk = :pk").set_exclusive_start_key(cursor).send().await.unwrap();
        cursor = page.last_evaluated_key().cloned();
        n += 1;
        loop {
            (_, total) = split(&page);
            if done() { break; }
        }
    }
    cursor
}

async fn raised_in_nested_bare_loops(client: &aws_sdk_dynamodb::Client, mut cursor: Cursor, mut total: usize) -> Cursor {
    let mut n = 0;
    while cursor.is_some() && n < total {
        let page = client.query().table_name("orders").key_condition_expression("pk = :pk").set_exclusive_start_key(cursor).send().await.unwrap();
        cursor = page.last_evaluated_key().cloned();
        n += 1;
        loop {
            loop {
                total += 1;
                if done() { break; }
            }
            if done() { break; }
        }
    }
    cursor
}

async fn counter_reset_in_bare_loop(client: &aws_sdk_dynamodb::Client, mut cursor: Cursor, mut total: usize) -> Cursor {
    let mut n = 0;
    while cursor.is_some() && n < total {
        let page = client.query().table_name("orders").key_condition_expression("pk = :pk").set_exclusive_start_key(cursor).send().await.unwrap();
        cursor = page.last_evaluated_key().cloned();
        n += 1;
        loop {
            n = 0;
            if done() { break; }
        }
    }
    cursor
}

async fn shifted_left(client: &aws_sdk_dynamodb::Client, mut cursor: Cursor, mut total: usize) -> Cursor {
    let mut n = 0;
    while cursor.is_some() && n < total {
        let page = client.query().table_name("orders").key_condition_expression("pk = :pk").set_exclusive_start_key(cursor).send().await.unwrap();
        cursor = page.last_evaluated_key().cloned();
        n += 1;
        total <<= 1;
    }
    cursor
}

async fn shifted_right(client: &aws_sdk_dynamodb::Client, mut cursor: Cursor, mut total: usize) -> Cursor {
    let mut n = 0;
    while cursor.is_some() && n < total {
        let page = client.query().table_name("orders").key_condition_expression("pk = :pk").set_exclusive_start_key(cursor).send().await.unwrap();
        cursor = page.last_evaluated_key().cloned();
        n += 1;
        total >>= 1;
    }
    cursor
}

async fn masked(client: &aws_sdk_dynamodb::Client, mut cursor: Cursor, mut total: usize) -> Cursor {
    let mut n = 0;
    while cursor.is_some() && n < total {
        let page = client.query().table_name("orders").key_condition_expression("pk = :pk").set_exclusive_start_key(cursor).send().await.unwrap();
        cursor = page.last_evaluated_key().cloned();
        n += 1;
        total &= 1;
    }
    cursor
}

async fn flagged(client: &aws_sdk_dynamodb::Client, mut cursor: Cursor, mut total: usize) -> Cursor {
    let mut n = 0;
    while cursor.is_some() && n < total {
        let page = client.query().table_name("orders").key_condition_expression("pk = :pk").set_exclusive_start_key(cursor).send().await.unwrap();
        cursor = page.last_evaluated_key().cloned();
        n += 1;
        total |= 1;
    }
    cursor
}

async fn toggled(client: &aws_sdk_dynamodb::Client, mut cursor: Cursor, mut total: usize) -> Cursor {
    let mut n = 0;
    while cursor.is_some() && n < total {
        let page = client.query().table_name("orders").key_condition_expression("pk = :pk").set_exclusive_start_key(cursor).send().await.unwrap();
        cursor = page.last_evaluated_key().cloned();
        n += 1;
        total ^= 1;
    }
    cursor
}

async fn lent_mutably(client: &aws_sdk_dynamodb::Client, mut cursor: Cursor, mut total: usize) -> Cursor {
    let mut n = 0;
    while cursor.is_some() && n < total {
        let page = client.query().table_name("orders").key_condition_expression("pk = :pk").set_exclusive_start_key(cursor).send().await.unwrap();
        cursor = page.last_evaluated_key().cloned();
        n += 1;
        grow(&mut total);
    }
    cursor
}

async fn lent_mutably_in_bare_loop(client: &aws_sdk_dynamodb::Client, mut cursor: Cursor, mut total: usize) -> Cursor {
    let mut n = 0;
    while cursor.is_some() && n < total {
        let page = client.query().table_name("orders").key_condition_expression("pk = :pk").set_exclusive_start_key(cursor).send().await.unwrap();
        cursor = page.last_evaluated_key().cloned();
        n += 1;
        loop {
            if grow(&mut total) { break; }
        }
    }
    cursor
}

async fn own_names_of_bare_loop(client: &aws_sdk_dynamodb::Client, mut cursor: Cursor, max: usize) -> Cursor {
    let mut n = 0;
    while cursor.is_some() && n < max {
        let page = client.query().table_name("orders").key_condition_expression("pk = :pk").set_exclusive_start_key(cursor).send().await.unwrap();
        cursor = page.last_evaluated_key().cloned();
        n += 1;
        loop {
            let mut max = 1;
            let mut n = 0;
            max += 1;
            n += max;
            if n > 3 { break; }
        }
    }
    cursor
}

async fn limit_only_read(client: &aws_sdk_dynamodb::Client, mut cursor: Cursor, max: usize) -> Cursor {
    let mut n = 0;
    let mut seen = 1;
    while cursor.is_some() && n < max {
        let page = client.query().table_name("orders").key_condition_expression("pk = :pk").set_exclusive_start_key(cursor).send().await.unwrap();
        cursor = page.last_evaluated_key().cloned();
        n += 1;
        loop {
            seen <<= 1;
            note(&max, &mut seen, &mut max.clone());
            if seen > max { break; }
        }
    }
    cursor
}

async fn cursor_from_bare_loop(client: &aws_sdk_dynamodb::Client, mut cursor: Cursor, max: usize) -> Cursor {
    let mut n = 0;
    while cursor.is_some() && n < max {
        let page = client.query().table_name("orders").key_condition_expression("pk = :pk").set_exclusive_start_key(cursor).send().await.unwrap();
        n += 1;
        loop {
            cursor = page.last_evaluated_key().cloned();
            if done() { break; }
        }
    }
    cursor
}

async fn lent_before_break_of_bare_loop(client: &aws_sdk_dynamodb::Client, mut cursor: Cursor, mut total: usize) -> Cursor {
    let mut n = 0;
    while cursor.is_some() && n < total {
        let page = client.query().table_name("orders").key_condition_expression("pk = :pk").set_exclusive_start_key(cursor).send().await.unwrap();
        cursor = page.last_evaluated_key().cloned();
        n += 1;
        loop {
            if done() {
                grow(&mut total);
                break;
            }
        }
    }
    cursor
}

async fn lent_in_leaving_block(client: &aws_sdk_dynamodb::Client, mut cursor: Cursor, max: usize) -> Cursor {
    let mut n = 0;
    while cursor.is_some() && n < max {
        let page = client.query().table_name("orders").key_condition_expression("pk = :pk").set_exclusive_start_key(cursor).send().await.unwrap();
        cursor = page.last_evaluated_key().cloned();
        n += 1;
        if stopped() {
            report(&mut n);
            break;
        }
    }
    cursor
}

async fn lent_before_return_of_bare_loop(client: &aws_sdk_dynamodb::Client, mut cursor: Cursor, max: usize) -> Cursor {
    let mut n = 0;
    while cursor.is_some() && n < max {
        let page = client.query().table_name("orders").key_condition_expression("pk = :pk").set_exclusive_start_key(cursor).send().await.unwrap();
        cursor = page.last_evaluated_key().cloned();
        n += 1;
        loop {
            if stopped() {
                report(&mut n);
                return cursor;
            }
            if done() { break; }
        }
    }
    cursor
}

async fn raised_before_labeled_break_of_bare_loop(client: &aws_sdk_dynamodb::Client, mut cursor: Cursor, mut total: usize) -> Cursor {
    let mut n = 0;
    'pages: while cursor.is_some() && n < total {
        let page = client.query().table_name("orders").key_condition_expression("pk = :pk").set_exclusive_start_key(cursor).send().await.unwrap();
        cursor = page.last_evaluated_key().cloned();
        n += 1;
        loop {
            if failed() {
                total += 1;
                break 'pages;
            }
            if done() { break; }
        }
    }
    cursor
}

async fn raised_before_labeled_break_of_while(client: &aws_sdk_dynamodb::Client, mut cursor: Cursor, mut total: usize) -> Cursor {
    let mut n = 0;
    'pages: while cursor.is_some() && n < total {
        let page = client.query().table_name("orders").key_condition_expression("pk = :pk").set_exclusive_start_key(cursor).send().await.unwrap();
        cursor = page.last_evaluated_key().cloned();
        n += 1;
        while !done() {
            if failed() {
                total += 1;
                break 'pages;
            }
        }
    }
    cursor
}

async fn lent_before_labeled_break_of_for(client: &aws_sdk_dynamodb::Client, mut cursor: Cursor, mut total: usize) -> Cursor {
    let mut n = 0;
    'pages: while cursor.is_some() && n < total {
        let page = client.query().table_name("orders").key_condition_expression("pk = :pk").set_exclusive_start_key(cursor).send().await.unwrap();
        cursor = page.last_evaluated_key().cloned();
        n += 1;
        for _ in 0..3 {
            if failed() {
                grow(&mut total);
                break 'pages;
            }
        }
    }
    cursor
}

async fn raised_before_labeled_break_of_middle_loop(client: &aws_sdk_dynamodb::Client, mut cursor: Cursor, mut total: usize) -> Cursor {
    let mut n = 0;
    while cursor.is_some() && n < total {
        let page = client.query().table_name("orders").key_condition_expression("pk = :pk").set_exclusive_start_key(cursor).send().await.unwrap();
        cursor = page.last_evaluated_key().cloned();
        n += 1;
        'rows: loop {
            loop {
                if failed() {
                    total += 1;
                    break 'rows;
                }
                if done() { break; }
            }
            if done() { break; }
        }
    }
    cursor
}

async fn raised_before_break_of_labeled_block(client: &aws_sdk_dynamodb::Client, mut cursor: Cursor, mut total: usize) -> Cursor {
    let mut n = 0;
    while cursor.is_some() && n < total {
        let page = client.query().table_name("orders").key_condition_expression("pk = :pk").set_exclusive_start_key(cursor).send().await.unwrap();
        cursor = page.last_evaluated_key().cloned();
        n += 1;
        'step: {
            if failed() {
                total += 1;
                break 'step;
            }
        }
    }
    cursor
}

async fn lent_in_break_value(client: &aws_sdk_dynamodb::Client, mut cursor: Cursor) -> Report {
    let mut n = 0;
    loop {
        let page = client.query().table_name("orders").key_condition_expression("pk = :pk").set_exclusive_start_key(cursor).send().await.unwrap();
        cursor = page.last_evaluated_key().cloned();
        n += 1;
        match checked(&page) {
            Ok(rows) => note(rows),
            Err(e) => break fail(&mut n, e),
        }
        if cursor.is_none() || n >= 5 { break Report::done(); }
    }
}

async fn lent_in_break_value_of_inner_loop(client: &aws_sdk_dynamodb::Client, mut cursor: Cursor, mut total: usize) -> Cursor {
    let mut n = 0;
    while cursor.is_some() && n < total {
        let page = client.query().table_name("orders").key_condition_expression("pk = :pk").set_exclusive_start_key(cursor).send().await.unwrap();
        cursor = page.last_evaluated_key().cloned();
        n += 1;
        let grown = loop {
            match next() {
                Some(_) => note(n),
                None => break grow(&mut total),
            }
        };
        note(grown);
    }
    cursor
}

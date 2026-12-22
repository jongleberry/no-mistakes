// A parameter reaches the SQL text through every kind of local: each case
// must report the parameter or list it as incomplete, never stay silent.

async fn pcopy_let_copy_straight(db: &::sqlx::PgPool, p: &str, flag: bool) -> Result<(), ::sqlx::Error> {
    let table = p;
    let sql = format!("SELECT * FROM {table}");
    ::sqlx::query(&sql).execute(db).await?;
    Ok(())
}

async fn pcopy_let_copy_if_lit_first(db: &::sqlx::PgPool, p: &str, flag: bool) -> Result<(), ::sqlx::Error> {
    let mut table = "items";
        if flag { table = p; }
    let sql = format!("SELECT * FROM {table}");
    ::sqlx::query(&sql).execute(db).await?;
    Ok(())
}

async fn pcopy_let_copy_if_param_first(db: &::sqlx::PgPool, p: &str, flag: bool) -> Result<(), ::sqlx::Error> {
    let mut table = p;
        if flag { table = "items"; }
    let sql = format!("SELECT * FROM {table}");
    ::sqlx::query(&sql).execute(db).await?;
    Ok(())
}

async fn pcopy_let_copy_match_arm(db: &::sqlx::PgPool, p: &str, flag: bool) -> Result<(), ::sqlx::Error> {
    let mut table = "items";
        match flag {
            true => { table = p; }
            false => {}
        }
    let sql = format!("SELECT * FROM {table}");
    ::sqlx::query(&sql).execute(db).await?;
    Ok(())
}

async fn pcopy_let_copy_loop(db: &::sqlx::PgPool, p: &str, flag: bool) -> Result<(), ::sqlx::Error> {
    let mut table = "items";
        while flag {
            table = p;
            break;
        }
    let sql = format!("SELECT * FROM {table}");
    ::sqlx::query(&sql).execute(db).await?;
    Ok(())
}

async fn pcopy_assign_straight(db: &::sqlx::PgPool, p: &str, flag: bool) -> Result<(), ::sqlx::Error> {
    let mut table = "items";
        table = p;
    let sql = format!("SELECT * FROM {table}");
    ::sqlx::query(&sql).execute(db).await?;
    Ok(())
}

async fn pcopy_assign_if_lit_first(db: &::sqlx::PgPool, p: &str, flag: bool) -> Result<(), ::sqlx::Error> {
    let mut table = "items";
        if flag { table = p; }
    let sql = format!("SELECT * FROM {table}");
    ::sqlx::query(&sql).execute(db).await?;
    Ok(())
}

async fn pcopy_assign_if_param_first(db: &::sqlx::PgPool, p: &str, flag: bool) -> Result<(), ::sqlx::Error> {
    let mut table = p;
        if flag { table = "items"; }
    let sql = format!("SELECT * FROM {table}");
    ::sqlx::query(&sql).execute(db).await?;
    Ok(())
}

async fn pcopy_assign_match_arm(db: &::sqlx::PgPool, p: &str, flag: bool) -> Result<(), ::sqlx::Error> {
    let mut table = "items";
        match flag {
            true => { table = p; }
            false => {}
        }
    let sql = format!("SELECT * FROM {table}");
    ::sqlx::query(&sql).execute(db).await?;
    Ok(())
}

async fn pcopy_assign_loop(db: &::sqlx::PgPool, p: &str, flag: bool) -> Result<(), ::sqlx::Error> {
    let mut table = "items";
        while flag {
            table = p;
            break;
        }
    let sql = format!("SELECT * FROM {table}");
    ::sqlx::query(&sql).execute(db).await?;
    Ok(())
}

async fn pcopy_to_string_straight(db: &::sqlx::PgPool, p: &str, flag: bool) -> Result<(), ::sqlx::Error> {
    let table = p.to_string();
    let sql = format!("SELECT * FROM {table}");
    ::sqlx::query(&sql).execute(db).await?;
    Ok(())
}

async fn pcopy_to_string_if_lit_first(db: &::sqlx::PgPool, p: &str, flag: bool) -> Result<(), ::sqlx::Error> {
    let mut table = "items".to_string();
        if flag { table = p.to_string(); }
    let sql = format!("SELECT * FROM {table}");
    ::sqlx::query(&sql).execute(db).await?;
    Ok(())
}

async fn pcopy_to_string_if_param_first(db: &::sqlx::PgPool, p: &str, flag: bool) -> Result<(), ::sqlx::Error> {
    let mut table = p.to_string();
        if flag { table = "items".to_string(); }
    let sql = format!("SELECT * FROM {table}");
    ::sqlx::query(&sql).execute(db).await?;
    Ok(())
}

async fn pcopy_to_string_match_arm(db: &::sqlx::PgPool, p: &str, flag: bool) -> Result<(), ::sqlx::Error> {
    let mut table = "items".to_string();
        match flag {
            true => { table = p.to_string(); }
            false => {}
        }
    let sql = format!("SELECT * FROM {table}");
    ::sqlx::query(&sql).execute(db).await?;
    Ok(())
}

async fn pcopy_to_string_loop(db: &::sqlx::PgPool, p: &str, flag: bool) -> Result<(), ::sqlx::Error> {
    let mut table = "items".to_string();
        while flag {
            table = p.to_string();
            break;
        }
    let sql = format!("SELECT * FROM {table}");
    ::sqlx::query(&sql).execute(db).await?;
    Ok(())
}

async fn pcopy_to_owned_straight(db: &::sqlx::PgPool, p: &str, flag: bool) -> Result<(), ::sqlx::Error> {
    let table = p.to_owned();
    let sql = format!("SELECT * FROM {table}");
    ::sqlx::query(&sql).execute(db).await?;
    Ok(())
}

async fn pcopy_to_owned_if_lit_first(db: &::sqlx::PgPool, p: &str, flag: bool) -> Result<(), ::sqlx::Error> {
    let mut table = "items".to_owned();
        if flag { table = p.to_owned(); }
    let sql = format!("SELECT * FROM {table}");
    ::sqlx::query(&sql).execute(db).await?;
    Ok(())
}

async fn pcopy_to_owned_if_param_first(db: &::sqlx::PgPool, p: &str, flag: bool) -> Result<(), ::sqlx::Error> {
    let mut table = p.to_owned();
        if flag { table = "items".to_owned(); }
    let sql = format!("SELECT * FROM {table}");
    ::sqlx::query(&sql).execute(db).await?;
    Ok(())
}

async fn pcopy_to_owned_match_arm(db: &::sqlx::PgPool, p: &str, flag: bool) -> Result<(), ::sqlx::Error> {
    let mut table = "items".to_owned();
        match flag {
            true => { table = p.to_owned(); }
            false => {}
        }
    let sql = format!("SELECT * FROM {table}");
    ::sqlx::query(&sql).execute(db).await?;
    Ok(())
}

async fn pcopy_to_owned_loop(db: &::sqlx::PgPool, p: &str, flag: bool) -> Result<(), ::sqlx::Error> {
    let mut table = "items".to_owned();
        while flag {
            table = p.to_owned();
            break;
        }
    let sql = format!("SELECT * FROM {table}");
    ::sqlx::query(&sql).execute(db).await?;
    Ok(())
}

async fn pcopy_clone_straight(db: &::sqlx::PgPool, p: &str, flag: bool) -> Result<(), ::sqlx::Error> {
    let table = p.clone();
    let sql = format!("SELECT * FROM {table}");
    ::sqlx::query(&sql).execute(db).await?;
    Ok(())
}

async fn pcopy_clone_if_lit_first(db: &::sqlx::PgPool, p: &str, flag: bool) -> Result<(), ::sqlx::Error> {
    let mut table = "items";
        if flag { table = p.clone(); }
    let sql = format!("SELECT * FROM {table}");
    ::sqlx::query(&sql).execute(db).await?;
    Ok(())
}

async fn pcopy_clone_if_param_first(db: &::sqlx::PgPool, p: &str, flag: bool) -> Result<(), ::sqlx::Error> {
    let mut table = p.clone();
        if flag { table = "items"; }
    let sql = format!("SELECT * FROM {table}");
    ::sqlx::query(&sql).execute(db).await?;
    Ok(())
}

async fn pcopy_clone_match_arm(db: &::sqlx::PgPool, p: &str, flag: bool) -> Result<(), ::sqlx::Error> {
    let mut table = "items";
        match flag {
            true => { table = p.clone(); }
            false => {}
        }
    let sql = format!("SELECT * FROM {table}");
    ::sqlx::query(&sql).execute(db).await?;
    Ok(())
}

async fn pcopy_clone_loop(db: &::sqlx::PgPool, p: &str, flag: bool) -> Result<(), ::sqlx::Error> {
    let mut table = "items";
        while flag {
            table = p.clone();
            break;
        }
    let sql = format!("SELECT * FROM {table}");
    ::sqlx::query(&sql).execute(db).await?;
    Ok(())
}

async fn pcopy_as_str_straight(db: &::sqlx::PgPool, p: String, flag: bool) -> Result<(), ::sqlx::Error> {
    let table = p.as_str();
    let sql = format!("SELECT * FROM {table}");
    ::sqlx::query(&sql).execute(db).await?;
    Ok(())
}

async fn pcopy_as_str_if_lit_first(db: &::sqlx::PgPool, p: String, flag: bool) -> Result<(), ::sqlx::Error> {
    let mut table = "items";
        if flag { table = p.as_str(); }
    let sql = format!("SELECT * FROM {table}");
    ::sqlx::query(&sql).execute(db).await?;
    Ok(())
}

async fn pcopy_as_str_if_param_first(db: &::sqlx::PgPool, p: String, flag: bool) -> Result<(), ::sqlx::Error> {
    let mut table = p.as_str();
        if flag { table = "items"; }
    let sql = format!("SELECT * FROM {table}");
    ::sqlx::query(&sql).execute(db).await?;
    Ok(())
}

async fn pcopy_as_str_match_arm(db: &::sqlx::PgPool, p: String, flag: bool) -> Result<(), ::sqlx::Error> {
    let mut table = "items";
        match flag {
            true => { table = p.as_str(); }
            false => {}
        }
    let sql = format!("SELECT * FROM {table}");
    ::sqlx::query(&sql).execute(db).await?;
    Ok(())
}

async fn pcopy_as_str_loop(db: &::sqlx::PgPool, p: String, flag: bool) -> Result<(), ::sqlx::Error> {
    let mut table = "items";
        while flag {
            table = p.as_str();
            break;
        }
    let sql = format!("SELECT * FROM {table}");
    ::sqlx::query(&sql).execute(db).await?;
    Ok(())
}

async fn pcopy_string_from_straight(db: &::sqlx::PgPool, p: &str, flag: bool) -> Result<(), ::sqlx::Error> {
    let table = String::from(p);
    let sql = format!("SELECT * FROM {table}");
    ::sqlx::query(&sql).execute(db).await?;
    Ok(())
}

async fn pcopy_string_from_if_lit_first(db: &::sqlx::PgPool, p: &str, flag: bool) -> Result<(), ::sqlx::Error> {
    let mut table = String::from("items");
        if flag { table = String::from(p); }
    let sql = format!("SELECT * FROM {table}");
    ::sqlx::query(&sql).execute(db).await?;
    Ok(())
}

async fn pcopy_string_from_if_param_first(db: &::sqlx::PgPool, p: &str, flag: bool) -> Result<(), ::sqlx::Error> {
    let mut table = String::from(p);
        if flag { table = String::from("items"); }
    let sql = format!("SELECT * FROM {table}");
    ::sqlx::query(&sql).execute(db).await?;
    Ok(())
}

async fn pcopy_string_from_match_arm(db: &::sqlx::PgPool, p: &str, flag: bool) -> Result<(), ::sqlx::Error> {
    let mut table = String::from("items");
        match flag {
            true => { table = String::from(p); }
            false => {}
        }
    let sql = format!("SELECT * FROM {table}");
    ::sqlx::query(&sql).execute(db).await?;
    Ok(())
}

async fn pcopy_string_from_loop(db: &::sqlx::PgPool, p: &str, flag: bool) -> Result<(), ::sqlx::Error> {
    let mut table = String::from("items");
        while flag {
            table = String::from(p);
            break;
        }
    let sql = format!("SELECT * FROM {table}");
    ::sqlx::query(&sql).execute(db).await?;
    Ok(())
}

async fn pcopy_two_params_joined(
    db: &::sqlx::PgPool,
    first_table: &str,
    second_table: &str,
    flag: bool,
) -> Result<(), ::sqlx::Error> {
    let mut table = first_table;
    if flag {
        table = second_table;
    }
    let sql = format!("SELECT * FROM {table}");
    ::sqlx::query(&sql).execute(db).await?;
    Ok(())
}

fn pcopy_helper_build_straight(
    sql_in: &str,
    flag: bool,
) -> ::sqlx::query::Query<'static, ::sqlx::Postgres, ::sqlx::postgres::PgArguments> {
    let table = sql_in.to_string();
    let sql = format!("SELECT * FROM {table}");
    ::sqlx::query(sql.leak())
}

async fn pcopy_helper_straight(db: &::sqlx::PgPool, p: &str, flag: bool) -> Result<(), ::sqlx::Error> {
    pcopy_helper_build_straight(p, flag).execute(db).await?;
    Ok(())
}

fn pcopy_helper_build_if_lit_first(
    sql_in: &str,
    flag: bool,
) -> ::sqlx::query::Query<'static, ::sqlx::Postgres, ::sqlx::postgres::PgArguments> {
    let mut table = "items".to_string();
        if flag { table = sql_in.to_string(); }
    let sql = format!("SELECT * FROM {table}");
    ::sqlx::query(sql.leak())
}

async fn pcopy_helper_if_lit_first(db: &::sqlx::PgPool, p: &str, flag: bool) -> Result<(), ::sqlx::Error> {
    pcopy_helper_build_if_lit_first(p, flag).execute(db).await?;
    Ok(())
}

fn pcopy_helper_build_if_param_first(
    sql_in: &str,
    flag: bool,
) -> ::sqlx::query::Query<'static, ::sqlx::Postgres, ::sqlx::postgres::PgArguments> {
    let mut table = sql_in.to_string();
        if flag { table = "items".to_string(); }
    let sql = format!("SELECT * FROM {table}");
    ::sqlx::query(sql.leak())
}

async fn pcopy_helper_if_param_first(db: &::sqlx::PgPool, p: &str, flag: bool) -> Result<(), ::sqlx::Error> {
    pcopy_helper_build_if_param_first(p, flag).execute(db).await?;
    Ok(())
}

fn pcopy_helper_build_match_arm(
    sql_in: &str,
    flag: bool,
) -> ::sqlx::query::Query<'static, ::sqlx::Postgres, ::sqlx::postgres::PgArguments> {
    let mut table = "items".to_string();
        match flag {
            true => { table = sql_in.to_string(); }
            false => {}
        }
    let sql = format!("SELECT * FROM {table}");
    ::sqlx::query(sql.leak())
}

async fn pcopy_helper_match_arm(db: &::sqlx::PgPool, p: &str, flag: bool) -> Result<(), ::sqlx::Error> {
    pcopy_helper_build_match_arm(p, flag).execute(db).await?;
    Ok(())
}

fn pcopy_helper_build_loop(
    sql_in: &str,
    flag: bool,
) -> ::sqlx::query::Query<'static, ::sqlx::Postgres, ::sqlx::postgres::PgArguments> {
    let mut table = "items".to_string();
        while flag {
            table = sql_in.to_string();
            break;
        }
    let sql = format!("SELECT * FROM {table}");
    ::sqlx::query(sql.leak())
}

async fn pcopy_helper_loop(db: &::sqlx::PgPool, p: &str, flag: bool) -> Result<(), ::sqlx::Error> {
    pcopy_helper_build_loop(p, flag).execute(db).await?;
    Ok(())
}

fn pcopy_helper_build_bare_match_arm(
    sql_in: &str,
    flag: bool,
) -> ::sqlx::query::Query<'static, ::sqlx::Postgres, ::sqlx::postgres::PgArguments> {
    let mut table = "items".to_string();
    match flag {
        true => table = sql_in.to_string(),
        false => {}
    }
    let sql = format!("SELECT * FROM {table}");
    ::sqlx::query(sql.leak())
}

async fn pcopy_helper_bare_match_arm(db: &::sqlx::PgPool, p: &str, flag: bool) -> Result<(), ::sqlx::Error> {
    pcopy_helper_build_bare_match_arm(p, flag).execute(db).await?;
    Ok(())
}

fn pcopy_helper_build_branch_shadow_write(
    sql_in: &str,
    flag: bool,
) -> ::sqlx::query::Query<'static, ::sqlx::Postgres, ::sqlx::postgres::PgArguments> {
    let mut table = "items".to_string();
    if flag {
        let shadow = sql_in.to_string();
        table = shadow;
    }
    let sql = format!("SELECT * FROM {table}");
    ::sqlx::query(sql.leak())
}

async fn pcopy_helper_branch_shadow_write(db: &::sqlx::PgPool, p: &str, flag: bool) -> Result<(), ::sqlx::Error> {
    pcopy_helper_build_branch_shadow_write(p, flag).execute(db).await?;
    Ok(())
}

async fn pcopy_push_str_in_branch(db: &::sqlx::PgPool, p: &str, flag: bool) -> Result<(), ::sqlx::Error> {
    let mut table = String::from("items");
    if flag { table.push_str(p); }
    let sql = format!("SELECT * FROM {table}");
    ::sqlx::query(&sql).execute(db).await?;
    Ok(())
}

// A match arm binding shadows the parameter only inside the arm: after the
// match the raw parameter is back, and the query must report it.
async fn pcopy_match_shadow_post_scope(db: &::sqlx::PgPool, table: &str, opt: Option<String>) -> Result<(), ::sqlx::Error> {
    match opt {
        Some(table) => {
            let sql = format!("SELECT * FROM {table}");
            ::sqlx::query(&sql).execute(db).await?;
        }
        None => {}
    }
    let sql = format!("SELECT * FROM {table}");
    ::sqlx::query(&sql).execute(db).await?;
    Ok(())
}

// The validation shape the docs recommend: the pattern reuses the parameter's
// name, so the SQL built inside the scope uses the parsed value, never the
// raw parameter. Nothing here may be reported.
async fn pcopy_let_else_shadow(db: &::sqlx::PgPool, table: &str) -> Result<(), ::sqlx::Error> {
    let Some(table) = Some(table.to_uppercase()) else {
        return Ok(());
    };
    let sql = format!("SELECT * FROM {table}");
    ::sqlx::query(&sql).execute(db).await?;
    Ok(())
}

fn pcopy_helper_build_local_query(
    sql_in: &str,
) -> ::sqlx::query::Query<'static, ::sqlx::Postgres, ::sqlx::postgres::PgArguments> {
    let sql = format!("SELECT * FROM {sql_in}");
    let query = ::sqlx::query(sql.leak());
    query
}

// A helper that keeps its query in a local still carries the parameter.
async fn pcopy_helper_local_query(db: &::sqlx::PgPool, p: &str) -> Result<(), ::sqlx::Error> {
    pcopy_helper_build_local_query(p).execute(db).await?;
    Ok(())
}

fn pcopy_helper_build_local_query_bind(
    sql_in: &str,
) -> ::sqlx::query::Query<'static, ::sqlx::Postgres, ::sqlx::postgres::PgArguments> {
    let sql = format!("SELECT * FROM {sql_in}");
    let query = ::sqlx::query(sql.leak());
    query.bind(1i32)
}

async fn pcopy_helper_local_query_bind(db: &::sqlx::PgPool, p: &str) -> Result<(), ::sqlx::Error> {
    pcopy_helper_build_local_query_bind(p).execute(db).await?;
    Ok(())
}

// SQL built up from an empty string constructor composes through push_str.
async fn pcopy_string_new_push_str(db: &::sqlx::PgPool, p: &str) -> Result<(), ::sqlx::Error> {
    let mut sql = String::new();
    sql.push_str("SELECT * FROM ");
    sql.push_str(p);
    ::sqlx::query(&sql).execute(db).await?;
    Ok(())
}

async fn pcopy_string_with_capacity_push_str(db: &::sqlx::PgPool, p: &str) -> Result<(), ::sqlx::Error> {
    let mut sql = String::with_capacity(64);
    sql.push_str("SELECT * FROM ");
    sql.push_str(p);
    ::sqlx::query(&sql).execute(db).await?;
    Ok(())
}

async fn pcopy_string_default_plus_assign(db: &::sqlx::PgPool, p: &str) -> Result<(), ::sqlx::Error> {
    let mut sql = String::default();
    sql += "SELECT * FROM ";
    sql += p;
    ::sqlx::query(&sql).execute(db).await?;
    Ok(())
}

fn pcopy_helper_build_string_new(
    sql_in: &str,
) -> ::sqlx::query::Query<'static, ::sqlx::Postgres, ::sqlx::postgres::PgArguments> {
    let mut sql = String::new();
    sql.push_str("SELECT * FROM ");
    sql.push_str(sql_in);
    ::sqlx::query(sql.leak())
}

async fn pcopy_helper_string_new(db: &::sqlx::PgPool, p: &str) -> Result<(), ::sqlx::Error> {
    pcopy_helper_build_string_new(p).execute(db).await?;
    Ok(())
}

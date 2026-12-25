// Bounded twins of the parameter-copy matrix: every name here is an
// integer, so nothing may be reported.

async fn pcopy_int_let_copy_straight(db: &::sqlx::PgPool, p: u32, flag: bool) -> Result<(), ::sqlx::Error> {
    let table = p;
    let sql = format!("SELECT * FROM items_{table}");
    ::sqlx::query(&sql).execute(db).await?;
    Ok(())
}

async fn pcopy_int_let_copy_if_lit_first(db: &::sqlx::PgPool, p: u32, flag: bool) -> Result<(), ::sqlx::Error> {
    let mut table = 0u32;
        if flag { table = p; }
    let sql = format!("SELECT * FROM items_{table}");
    ::sqlx::query(&sql).execute(db).await?;
    Ok(())
}

async fn pcopy_int_let_copy_if_param_first(db: &::sqlx::PgPool, p: u32, flag: bool) -> Result<(), ::sqlx::Error> {
    let mut table = p;
        if flag { table = 0u32; }
    let sql = format!("SELECT * FROM items_{table}");
    ::sqlx::query(&sql).execute(db).await?;
    Ok(())
}

async fn pcopy_int_let_copy_match_arm(db: &::sqlx::PgPool, p: u32, flag: bool) -> Result<(), ::sqlx::Error> {
    let mut table = 0u32;
        match flag {
            true => { table = p; }
            false => {}
        }
    let sql = format!("SELECT * FROM items_{table}");
    ::sqlx::query(&sql).execute(db).await?;
    Ok(())
}

async fn pcopy_int_let_copy_loop(db: &::sqlx::PgPool, p: u32, flag: bool) -> Result<(), ::sqlx::Error> {
    let mut table = 0u32;
        while flag {
            table = p;
            break;
        }
    let sql = format!("SELECT * FROM items_{table}");
    ::sqlx::query(&sql).execute(db).await?;
    Ok(())
}

async fn pcopy_int_assign_straight(db: &::sqlx::PgPool, p: u32, flag: bool) -> Result<(), ::sqlx::Error> {
    let mut table = 0u32;
        table = p;
    let sql = format!("SELECT * FROM items_{table}");
    ::sqlx::query(&sql).execute(db).await?;
    Ok(())
}

async fn pcopy_int_assign_if_lit_first(db: &::sqlx::PgPool, p: u32, flag: bool) -> Result<(), ::sqlx::Error> {
    let mut table = 0u32;
        if flag { table = p; }
    let sql = format!("SELECT * FROM items_{table}");
    ::sqlx::query(&sql).execute(db).await?;
    Ok(())
}

async fn pcopy_int_assign_if_param_first(db: &::sqlx::PgPool, p: u32, flag: bool) -> Result<(), ::sqlx::Error> {
    let mut table = p;
        if flag { table = 0u32; }
    let sql = format!("SELECT * FROM items_{table}");
    ::sqlx::query(&sql).execute(db).await?;
    Ok(())
}

async fn pcopy_int_assign_match_arm(db: &::sqlx::PgPool, p: u32, flag: bool) -> Result<(), ::sqlx::Error> {
    let mut table = 0u32;
        match flag {
            true => { table = p; }
            false => {}
        }
    let sql = format!("SELECT * FROM items_{table}");
    ::sqlx::query(&sql).execute(db).await?;
    Ok(())
}

async fn pcopy_int_assign_loop(db: &::sqlx::PgPool, p: u32, flag: bool) -> Result<(), ::sqlx::Error> {
    let mut table = 0u32;
        while flag {
            table = p;
            break;
        }
    let sql = format!("SELECT * FROM items_{table}");
    ::sqlx::query(&sql).execute(db).await?;
    Ok(())
}

async fn pcopy_int_to_string_straight(db: &::sqlx::PgPool, p: u32, flag: bool) -> Result<(), ::sqlx::Error> {
    let table = p.to_string();
    let sql = format!("SELECT * FROM items_{table}");
    ::sqlx::query(&sql).execute(db).await?;
    Ok(())
}

async fn pcopy_int_to_string_if_lit_first(db: &::sqlx::PgPool, p: u32, flag: bool) -> Result<(), ::sqlx::Error> {
    let mut table = "items".to_string();
        if flag { table = p.to_string(); }
    let sql = format!("SELECT * FROM items_{table}");
    ::sqlx::query(&sql).execute(db).await?;
    Ok(())
}

async fn pcopy_int_to_string_if_param_first(db: &::sqlx::PgPool, p: u32, flag: bool) -> Result<(), ::sqlx::Error> {
    let mut table = p.to_string();
        if flag { table = "items".to_string(); }
    let sql = format!("SELECT * FROM items_{table}");
    ::sqlx::query(&sql).execute(db).await?;
    Ok(())
}

async fn pcopy_int_to_string_match_arm(db: &::sqlx::PgPool, p: u32, flag: bool) -> Result<(), ::sqlx::Error> {
    let mut table = "items".to_string();
        match flag {
            true => { table = p.to_string(); }
            false => {}
        }
    let sql = format!("SELECT * FROM items_{table}");
    ::sqlx::query(&sql).execute(db).await?;
    Ok(())
}

async fn pcopy_int_to_string_loop(db: &::sqlx::PgPool, p: u32, flag: bool) -> Result<(), ::sqlx::Error> {
    let mut table = "items".to_string();
        while flag {
            table = p.to_string();
            break;
        }
    let sql = format!("SELECT * FROM items_{table}");
    ::sqlx::query(&sql).execute(db).await?;
    Ok(())
}

async fn pcopy_int_to_owned_straight(db: &::sqlx::PgPool, p: u32, flag: bool) -> Result<(), ::sqlx::Error> {
    let table = p.to_owned();
    let sql = format!("SELECT * FROM items_{table}");
    ::sqlx::query(&sql).execute(db).await?;
    Ok(())
}

async fn pcopy_int_to_owned_if_lit_first(db: &::sqlx::PgPool, p: u32, flag: bool) -> Result<(), ::sqlx::Error> {
    let mut table = 0u32;
        if flag { table = p.to_owned(); }
    let sql = format!("SELECT * FROM items_{table}");
    ::sqlx::query(&sql).execute(db).await?;
    Ok(())
}

async fn pcopy_int_to_owned_if_param_first(db: &::sqlx::PgPool, p: u32, flag: bool) -> Result<(), ::sqlx::Error> {
    let mut table = p.to_owned();
        if flag { table = 0u32; }
    let sql = format!("SELECT * FROM items_{table}");
    ::sqlx::query(&sql).execute(db).await?;
    Ok(())
}

async fn pcopy_int_to_owned_match_arm(db: &::sqlx::PgPool, p: u32, flag: bool) -> Result<(), ::sqlx::Error> {
    let mut table = 0u32;
        match flag {
            true => { table = p.to_owned(); }
            false => {}
        }
    let sql = format!("SELECT * FROM items_{table}");
    ::sqlx::query(&sql).execute(db).await?;
    Ok(())
}

async fn pcopy_int_to_owned_loop(db: &::sqlx::PgPool, p: u32, flag: bool) -> Result<(), ::sqlx::Error> {
    let mut table = 0u32;
        while flag {
            table = p.to_owned();
            break;
        }
    let sql = format!("SELECT * FROM items_{table}");
    ::sqlx::query(&sql).execute(db).await?;
    Ok(())
}

async fn pcopy_int_clone_straight(db: &::sqlx::PgPool, p: u32, flag: bool) -> Result<(), ::sqlx::Error> {
    let table = p.clone();
    let sql = format!("SELECT * FROM items_{table}");
    ::sqlx::query(&sql).execute(db).await?;
    Ok(())
}

async fn pcopy_int_clone_if_lit_first(db: &::sqlx::PgPool, p: u32, flag: bool) -> Result<(), ::sqlx::Error> {
    let mut table = 0u32;
        if flag { table = p.clone(); }
    let sql = format!("SELECT * FROM items_{table}");
    ::sqlx::query(&sql).execute(db).await?;
    Ok(())
}

async fn pcopy_int_clone_if_param_first(db: &::sqlx::PgPool, p: u32, flag: bool) -> Result<(), ::sqlx::Error> {
    let mut table = p.clone();
        if flag { table = 0u32; }
    let sql = format!("SELECT * FROM items_{table}");
    ::sqlx::query(&sql).execute(db).await?;
    Ok(())
}

async fn pcopy_int_clone_match_arm(db: &::sqlx::PgPool, p: u32, flag: bool) -> Result<(), ::sqlx::Error> {
    let mut table = 0u32;
        match flag {
            true => { table = p.clone(); }
            false => {}
        }
    let sql = format!("SELECT * FROM items_{table}");
    ::sqlx::query(&sql).execute(db).await?;
    Ok(())
}

async fn pcopy_int_clone_loop(db: &::sqlx::PgPool, p: u32, flag: bool) -> Result<(), ::sqlx::Error> {
    let mut table = 0u32;
        while flag {
            table = p.clone();
            break;
        }
    let sql = format!("SELECT * FROM items_{table}");
    ::sqlx::query(&sql).execute(db).await?;
    Ok(())
}

async fn pcopy_int_as_str_straight(db: &::sqlx::PgPool, p: u32, flag: bool) -> Result<(), ::sqlx::Error> {
    let p_string = p.to_string();
        let table = p_string.as_str();
    let sql = format!("SELECT * FROM items_{table}");
    ::sqlx::query(&sql).execute(db).await?;
    Ok(())
}

async fn pcopy_int_as_str_if_lit_first(db: &::sqlx::PgPool, p: u32, flag: bool) -> Result<(), ::sqlx::Error> {
    let p_string = p.to_string();
        let mut table = "items";
        if flag { table = p_string.as_str(); }
    let sql = format!("SELECT * FROM items_{table}");
    ::sqlx::query(&sql).execute(db).await?;
    Ok(())
}

async fn pcopy_int_as_str_if_param_first(db: &::sqlx::PgPool, p: u32, flag: bool) -> Result<(), ::sqlx::Error> {
    let p_string = p.to_string();
        let mut table = p_string.as_str();
        if flag { table = "items"; }
    let sql = format!("SELECT * FROM items_{table}");
    ::sqlx::query(&sql).execute(db).await?;
    Ok(())
}

async fn pcopy_int_as_str_match_arm(db: &::sqlx::PgPool, p: u32, flag: bool) -> Result<(), ::sqlx::Error> {
    let p_string = p.to_string();
        let mut table = "items";
        match flag {
            true => { table = p_string.as_str(); }
            false => {}
        }
    let sql = format!("SELECT * FROM items_{table}");
    ::sqlx::query(&sql).execute(db).await?;
    Ok(())
}

async fn pcopy_int_as_str_loop(db: &::sqlx::PgPool, p: u32, flag: bool) -> Result<(), ::sqlx::Error> {
    let p_string = p.to_string();
        let mut table = "items";
        while flag {
            table = p_string.as_str();
            break;
        }
    let sql = format!("SELECT * FROM items_{table}");
    ::sqlx::query(&sql).execute(db).await?;
    Ok(())
}

async fn pcopy_int_string_from_straight(db: &::sqlx::PgPool, p: u32, flag: bool) -> Result<(), ::sqlx::Error> {
    let p_string = p.to_string();
        let table = String::from(p_string);
    let sql = format!("SELECT * FROM items_{table}");
    ::sqlx::query(&sql).execute(db).await?;
    Ok(())
}

async fn pcopy_int_string_from_if_lit_first(db: &::sqlx::PgPool, p: u32, flag: bool) -> Result<(), ::sqlx::Error> {
    let p_string = p.to_string();
        let mut table = String::from("items");
        if flag { table = String::from(p_string); }
    let sql = format!("SELECT * FROM items_{table}");
    ::sqlx::query(&sql).execute(db).await?;
    Ok(())
}

async fn pcopy_int_string_from_if_param_first(db: &::sqlx::PgPool, p: u32, flag: bool) -> Result<(), ::sqlx::Error> {
    let p_string = p.to_string();
        let mut table = String::from(p_string);
        if flag { table = String::from("items"); }
    let sql = format!("SELECT * FROM items_{table}");
    ::sqlx::query(&sql).execute(db).await?;
    Ok(())
}

async fn pcopy_int_string_from_match_arm(db: &::sqlx::PgPool, p: u32, flag: bool) -> Result<(), ::sqlx::Error> {
    let p_string = p.to_string();
        let mut table = String::from("items");
        match flag {
            true => { table = String::from(p_string); }
            false => {}
        }
    let sql = format!("SELECT * FROM items_{table}");
    ::sqlx::query(&sql).execute(db).await?;
    Ok(())
}

async fn pcopy_int_string_from_loop(db: &::sqlx::PgPool, p: u32, flag: bool) -> Result<(), ::sqlx::Error> {
    let p_string = p.to_string();
        let mut table = String::from("items");
        while flag {
            table = String::from(p_string);
            break;
        }
    let sql = format!("SELECT * FROM items_{table}");
    ::sqlx::query(&sql).execute(db).await?;
    Ok(())
}

async fn pcopy_int_two_params_joined(
    db: &::sqlx::PgPool,
    first_id: u32,
    second_id: u32,
    flag: bool,
) -> Result<(), ::sqlx::Error> {
    let mut table = first_id;
    if flag {
        table = second_id;
    }
    let sql = format!("SELECT * FROM items_{table}");
    ::sqlx::query(&sql).execute(db).await?;
    Ok(())
}

fn pcopy_int_helper_build_straight(
    id_in: u32,
    flag: bool,
) -> ::sqlx::query::Query<'static, ::sqlx::Postgres, ::sqlx::postgres::PgArguments> {
    let table = id_in.to_string();
    let sql = format!("SELECT * FROM items_{table}");
    ::sqlx::query(sql.leak())
}

async fn pcopy_int_helper_straight(db: &::sqlx::PgPool, p: u32, flag: bool) -> Result<(), ::sqlx::Error> {
    pcopy_int_helper_build_straight(p, flag).execute(db).await?;
    Ok(())
}

fn pcopy_int_helper_build_if_lit_first(
    id_in: u32,
    flag: bool,
) -> ::sqlx::query::Query<'static, ::sqlx::Postgres, ::sqlx::postgres::PgArguments> {
    let mut table = "items".to_string();
        if flag { table = id_in.to_string(); }
    let sql = format!("SELECT * FROM items_{table}");
    ::sqlx::query(sql.leak())
}

async fn pcopy_int_helper_if_lit_first(db: &::sqlx::PgPool, p: u32, flag: bool) -> Result<(), ::sqlx::Error> {
    pcopy_int_helper_build_if_lit_first(p, flag).execute(db).await?;
    Ok(())
}

fn pcopy_int_helper_build_if_param_first(
    id_in: u32,
    flag: bool,
) -> ::sqlx::query::Query<'static, ::sqlx::Postgres, ::sqlx::postgres::PgArguments> {
    let mut table = id_in.to_string();
        if flag { table = "items".to_string(); }
    let sql = format!("SELECT * FROM items_{table}");
    ::sqlx::query(sql.leak())
}

async fn pcopy_int_helper_if_param_first(db: &::sqlx::PgPool, p: u32, flag: bool) -> Result<(), ::sqlx::Error> {
    pcopy_int_helper_build_if_param_first(p, flag).execute(db).await?;
    Ok(())
}

fn pcopy_int_helper_build_match_arm(
    id_in: u32,
    flag: bool,
) -> ::sqlx::query::Query<'static, ::sqlx::Postgres, ::sqlx::postgres::PgArguments> {
    let mut table = "items".to_string();
        match flag {
            true => { table = id_in.to_string(); }
            false => {}
        }
    let sql = format!("SELECT * FROM items_{table}");
    ::sqlx::query(sql.leak())
}

async fn pcopy_int_helper_match_arm(db: &::sqlx::PgPool, p: u32, flag: bool) -> Result<(), ::sqlx::Error> {
    pcopy_int_helper_build_match_arm(p, flag).execute(db).await?;
    Ok(())
}

fn pcopy_int_helper_build_loop(
    id_in: u32,
    flag: bool,
) -> ::sqlx::query::Query<'static, ::sqlx::Postgres, ::sqlx::postgres::PgArguments> {
    let mut table = "items".to_string();
        while flag {
            table = id_in.to_string();
            break;
        }
    let sql = format!("SELECT * FROM items_{table}");
    ::sqlx::query(sql.leak())
}

async fn pcopy_int_helper_loop(db: &::sqlx::PgPool, p: u32, flag: bool) -> Result<(), ::sqlx::Error> {
    pcopy_int_helper_build_loop(p, flag).execute(db).await?;
    Ok(())
}

fn pcopy_int_helper_build_bare_match_arm(
    sql_in: u32,
    flag: bool,
) -> ::sqlx::query::Query<'static, ::sqlx::Postgres, ::sqlx::postgres::PgArguments> {
    let mut table = 0u32;
    match flag {
        true => table = sql_in,
        false => {}
    }
    let sql = format!("SELECT * FROM items_{table}");
    ::sqlx::query(sql.leak())
}

async fn pcopy_int_helper_bare_match_arm(db: &::sqlx::PgPool, p: u32, flag: bool) -> Result<(), ::sqlx::Error> {
    pcopy_int_helper_build_bare_match_arm(p, flag).execute(db).await?;
    Ok(())
}

fn pcopy_int_helper_build_branch_shadow_write(
    sql_in: u32,
    flag: bool,
) -> ::sqlx::query::Query<'static, ::sqlx::Postgres, ::sqlx::postgres::PgArguments> {
    let mut table = 0u32;
    if flag {
        let shadow = sql_in;
        table = shadow;
    }
    let sql = format!("SELECT * FROM items_{table}");
    ::sqlx::query(sql.leak())
}

async fn pcopy_int_helper_branch_shadow_write(db: &::sqlx::PgPool, p: u32, flag: bool) -> Result<(), ::sqlx::Error> {
    pcopy_int_helper_build_branch_shadow_write(p, flag).execute(db).await?;
    Ok(())
}

async fn pcopy_int_push_str_in_branch(db: &::sqlx::PgPool, p: u32, flag: bool) -> Result<(), ::sqlx::Error> {
    let mut table = String::from("items_");
    if flag { table.push_str(&p.to_string()); }
    let sql = format!("SELECT * FROM {table}");
    ::sqlx::query(&sql).execute(db).await?;
    Ok(())
}

async fn pcopy_int_match_shadow_post_scope(db: &::sqlx::PgPool, table: u32, opt: Option<u32>) -> Result<(), ::sqlx::Error> {
    match opt {
        Some(table) => {
            let sql = format!("SELECT * FROM items_{table}");
            ::sqlx::query(&sql).execute(db).await?;
        }
        None => {}
    }
    let sql = format!("SELECT * FROM items_{table}");
    ::sqlx::query(&sql).execute(db).await?;
    Ok(())
}

async fn pcopy_int_let_else_shadow(db: &::sqlx::PgPool, table: u32) -> Result<(), ::sqlx::Error> {
    let Some(table) = Some(table + 1) else {
        return Ok(());
    };
    let sql = format!("SELECT * FROM items_{table}");
    ::sqlx::query(&sql).execute(db).await?;
    Ok(())
}

async fn pcopy_int_string_new_push_str(db: &::sqlx::PgPool, p: u32) -> Result<(), ::sqlx::Error> {
    let mut sql = String::new();
    sql.push_str("SELECT * FROM items_");
    sql.push_str(&p.to_string());
    ::sqlx::query(&sql).execute(db).await?;
    Ok(())
}

async fn pcopy_int_string_default_plus_assign(db: &::sqlx::PgPool, p: u32) -> Result<(), ::sqlx::Error> {
    let mut sql = String::default();
    sql += "SELECT * FROM items_";
    sql += &p.to_string();
    ::sqlx::query(&sql).execute(db).await?;
    Ok(())
}

// Four independent filters give more combinations than are kept; all are literal.
pub async fn optional_filters(
    db: &sqlx::PgPool,
    fixture_a: Option<i64>,
    fixture_b: Option<&str>,
    fixture_c: Option<&str>,
    fixture_d: Option<i64>,
) -> Result<(), sqlx::Error> {
    let mut builder = sqlx::QueryBuilder::new("SELECT id FROM fixture_items WHERE true");
    if let Some(fixture_a) = fixture_a {
        builder.push(" AND fixture_a = ").push_bind(fixture_a);
    }
    if let Some(fixture_b) = fixture_b {
        builder.push(" AND fixture_b = ").push_bind(fixture_b);
    }
    if let Some(fixture_c) = fixture_c {
        builder.push(" AND fixture_c = ").push_bind(fixture_c);
    }
    if let Some(fixture_d) = fixture_d {
        builder.push(" AND fixture_d = ").push_bind(fixture_d);
    }
    builder.build().fetch_all(db).await?;
    Ok(())
}

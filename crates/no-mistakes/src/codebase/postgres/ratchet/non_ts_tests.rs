use super::{exemptions as raw_exemptions, fingerprint_call as raw_fp, NonTsLanguage, Span};
use std::{collections::BTreeMap, path::Path};

fn fingerprint_call(s: &str, at: u32, rs: bool, l: Option<&BTreeMap<Span, String>>) -> String {
    raw_fp(
        s,
        at,
        NonTsLanguage::from_path(Path::new(if rs { "a.rs" } else { "a.py" })),
        l,
    )
}
fn exemptions(s: &str, rs: bool) -> BTreeMap<usize, String> {
    raw_exemptions(
        s,
        NonTsLanguage::from_path(Path::new(if rs { "a.rs" } else { "a.py" })),
    )
}

#[test]
fn python_call_fingerprints_trim_nested_call_commas_but_keep_single_tuples() {
    let plain = fingerprint_call("cur.execute(make_sql(a, b))", 0, false, None);
    let nested_comma = fingerprint_call("cur.execute(make_sql(a, b,))", 0, false, None);
    let both_commas = fingerprint_call("cur.execute(make_sql(a, b,),)", 0, false, None);
    assert_eq!(plain, nested_comma);
    assert_eq!(plain, both_commas);

    let tuple_arg = fingerprint_call("cur.execute(sql, (a,))", 0, false, None);
    let tuple_outer_comma = fingerprint_call("cur.execute(sql, (a,),)", 0, false, None);
    let grouped_arg = fingerprint_call("cur.execute(sql, (a))", 0, false, None);
    assert_eq!(tuple_arg, tuple_outer_comma);
    assert_ne!(tuple_arg, grouped_arg);
    let py_pair = fingerprint_call("cur.execute(sql, (a, b))", 0, false, None);
    let py_pair_comma = fingerprint_call("cur.execute(sql, (a, b,))", 0, false, None);
    assert_eq!(py_pair, py_pair_comma);
    assert_ne!(
        fingerprint_call("cur.execute(sql, ([a, b],))", 0, false, None),
        fingerprint_call("cur.execute(sql, ([a, b]))", 0, false, None)
    );
    assert_ne!(
        fingerprint_call("cur.execute(sql, (lambda x, y: x + y,))", 0, false, None),
        fingerprint_call("cur.execute(sql, (lambda x, y: x + y))", 0, false, None)
    );

    let list_plain = fingerprint_call("cur.execute(sql, [a, b])", 0, false, None);
    let list_comma = fingerprint_call("cur.execute(sql, [a, b,])", 0, false, None);
    assert_eq!(list_plain, list_comma);
    let dict_plain = fingerprint_call("cur.execute(sql, {'a': 1})", 0, false, None);
    let dict_comma = fingerprint_call("cur.execute(sql, {'a': 1,})", 0, false, None);
    assert_eq!(dict_plain, dict_comma);
    let subscript_tuple = fingerprint_call("cur.execute(rows[a,])", 0, false, None);
    let subscript_single = fingerprint_call("cur.execute(rows[a])", 0, false, None);
    assert_ne!(subscript_tuple, subscript_single);

    let py_fp = |src: &str| {
        let (_, lits) =
            crate::codebase::postgres::prepared::python_sql::extract(src, true).unwrap();
        fingerprint_call(src, 0, false, Some(&lits))
    };
    assert_eq!(
        py_fp("cur.execute(b'SELECT ' + x)"),
        py_fp("cur.execute(b\"SELECT \" + x)")
    );
    assert_ne!(
        py_fp("cur.execute(b'SELECT ' + x)"),
        py_fp("cur.execute('SELECT ' + x)")
    );
    assert_eq!(
        py_fp("cur.execute('SELECT ' '1' + x)"),
        py_fp("cur.execute(\"SELECT 1\" + x)")
    );
    assert_eq!(
        py_fp("cur.execute(b'SELECT ' b\"1\" + x)"),
        py_fp("cur.execute(b\"SELECT 1\" + x)")
    );

    let rust_call = fingerprint_call("sqlx::query(sql)", 0, true, None);
    let rust_call_comma = fingerprint_call("sqlx::query(sql,)", 0, true, None);
    assert_eq!(rust_call, rust_call_comma);
    let rust_slice = fingerprint_call("client.query(sql, &[&a, &b])", 0, true, None);
    let rust_slice_comma = fingerprint_call("client.query(sql, &[&a, &b,])", 0, true, None);
    assert_eq!(rust_slice, rust_slice_comma);
    let rust_nested = fingerprint_call("client.query(make_sql(a, b), Foo { a, b })", 0, true, None);
    let rust_nested_comma = fingerprint_call(
        "client.query(make_sql(a, b,), Foo { a, b, },)",
        0,
        true,
        None,
    );
    assert_eq!(rust_nested, rust_nested_comma);
    let rust_tuple_one = fingerprint_call("client.query(sql, (a,))", 0, true, None);
    let rust_grouped = fingerprint_call("client.query(sql, (a))", 0, true, None);
    assert_ne!(rust_tuple_one, rust_grouped);
    let rust_tuple_two = fingerprint_call("client.query(sql, (a, b))", 0, true, None);
    let rust_tuple_two_comma = fingerprint_call("client.query(sql, (a, b,))", 0, true, None);
    assert_eq!(rust_tuple_two, rust_tuple_two_comma);
    let rust_macro = fingerprint_call("sqlx::query!(sql)", 0, true, None);
    let rust_macro_comma = fingerprint_call("sqlx::query!(sql,)", 0, true, None);
    assert_ne!(rust_macro, rust_macro_comma);
    let rust_brace_macro = fingerprint_call("sqlx::query!{sql}", 0, true, None);
    let rust_brace_macro_comma = fingerprint_call("sqlx::query!{sql,}", 0, true, None);
    assert_ne!(rust_brace_macro, rust_brace_macro_comma);
    let rust_nested_macro =
        fingerprint_call("client.query(&make_sql!([name]), &[])", 0, true, None);
    let rust_nested_macro_comma =
        fingerprint_call("client.query(&make_sql!([name,]), &[])", 0, true, None);
    assert_ne!(rust_nested_macro, rust_nested_macro_comma);
    let rust_generic_tuple =
        fingerprint_call("client.query(&sql, &(make::<A, B>,))", 0, true, None);
    let rust_generic_paren = fingerprint_call("client.query(&sql, &(make::<A, B>))", 0, true, None);
    assert_ne!(rust_generic_tuple, rust_generic_paren);
    assert_eq!(
        fingerprint_call("client.query(&sql, &(make::<A, B>, other))", 0, true, None),
        fingerprint_call("client.query(&sql, &(make::<A, B>, other,))", 0, true, None)
    );
    assert_ne!(
        fingerprint_call("client.query(&sql, &(|a, b| a + b,))", 0, true, None),
        fingerprint_call("client.query(&sql, &(|a, b| a + b))", 0, true, None)
    );
    assert_ne!(
        fingerprint_call("client.query(&sql, |(_ ,)| {})", 0, true, None),
        fingerprint_call("client.query(&sql, |(_ )| {})", 0, true, None)
    );
    assert_eq!(
        fingerprint_call("client.query(&sql, |(_, _,)| {})", 0, true, None),
        fingerprint_call("client.query(&sql, |(_, _)| {})", 0, true, None)
    );
    assert_ne!(
        fingerprint_call(
            "client.query(&sql, make::<(&'static str,)>())",
            0,
            true,
            None
        ),
        fingerprint_call(
            "client.query(&sql, make::<(&'static str)>())",
            0,
            true,
            None
        )
    );
    assert_eq!(
        fingerprint_call(
            "client.query(&sql, make::<(&'static str, &'static str,)>())",
            0,
            true,
            None
        ),
        fingerprint_call(
            "client.query(&sql, make::<(&'static str, &'static str)>())",
            0,
            true,
            None
        )
    );
    assert_ne!(
        fingerprint_call("client.query(&sql, &(@,))", 0, true, None),
        fingerprint_call("client.query(&sql, &(@))", 0, true, None)
    );
    assert_eq!(
        fingerprint_call("client.query(&sql, &(@, @,))", 0, true, None),
        fingerprint_call("client.query(&sql, &(@, @))", 0, true, None)
    );
    assert_ne!(
        fingerprint_call(
            "cur.execute(make_sql((lambda x=lambda a, b: a, y=0: x,)))",
            0,
            false,
            None,
        ),
        fingerprint_call(
            "cur.execute(make_sql((lambda x=lambda a, b: a, y=0: x)))",
            0,
            false,
            None,
        ),
    );
    assert_eq!(
        fingerprint_call(
            "cur.execute(make_sql((lambda x=lambda a, b: a: x, y)))",
            0,
            false,
            None,
        ),
        fingerprint_call(
            "cur.execute(make_sql((lambda x=lambda a, b: a: x, y,)))",
            0,
            false,
            None,
        ),
    );
    assert_eq!(
        fingerprint_call("client.query(生成(value), &[])", 0, true, None),
        fingerprint_call("client.query(生成(value,), &[])", 0, true, None),
    );
    assert_eq!(
        fingerprint_call("client.query(r#match(value), &[])", 0, true, None),
        fingerprint_call("client.query(r#match(value,), &[])", 0, true, None),
    );

    let py_reasons = exemptions(
        "# no-mistakes-unanalyzable: dynamic\ncur.execute(sql)\n",
        false,
    );
    assert_eq!(py_reasons.get(&2).map(String::as_str), Some("dynamic"));
    let rs_reasons = exemptions(
        "// plain comment\nsqlx::query(sql); // no-mistakes-unanalyzable: helper\n",
        true,
    );
    assert_eq!(rs_reasons.get(&2).map(String::as_str), Some("helper"));
    assert_eq!(rs_reasons.len(), 1);
}

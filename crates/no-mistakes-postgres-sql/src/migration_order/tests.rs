use super::{cmp_sql_rel, sort_sql_files};

fn sorted(files: &[&str]) -> Vec<String> {
    let mut files: Vec<String> = files.iter().map(ToString::to_string).collect();
    sort_sql_files(&mut files, String::clone);
    files
}

/// Every pair in the list agrees with the comparison, so the list is the only
/// order the comparison allows.
fn agrees_with_comparison(files: &[String]) -> bool {
    files.iter().enumerate().all(|(index, left)| {
        files[index + 1..]
            .iter()
            .all(|right| cmp_sql_rel(left, right).is_lt())
    })
}

#[test]
fn numbered_and_unnumbered_files_keep_their_own_order() {
    let expected = [
        "a/9.sql",
        "db/1_init.sql",
        "db/2_users.sql",
        "db/10_orders.sql",
        "db/grants.sql",
        "db/views.sql",
    ];
    let mut listed = expected;
    listed.reverse();
    assert_eq!(sorted(&listed), expected);
    let prefixed = ["base.sql", "v2.sql", "v10.sql", "views.sql"];
    assert_eq!(
        sorted(&["views.sql", "v10.sql", "base.sql", "v2.sql"]),
        prefixed
    );
    // The number decides between two numbered names, whatever comes before it.
    let named = ["create_users_1.sql", "alter_users_2.sql"];
    assert_eq!(sorted(&["alter_users_2.sql", "create_users_1.sql"]), named);
}

#[test]
fn a_circle_has_one_order_whatever_the_listing() {
    let expected = ["accounts.sql", "s3.sql", "h264.sql", "orders.sql"];
    for listed in [
        ["accounts.sql", "h264.sql", "orders.sql", "s3.sql"],
        ["s3.sql", "orders.sql", "h264.sql", "accounts.sql"],
        ["orders.sql", "s3.sql", "accounts.sql", "h264.sql"],
    ] {
        assert_eq!(sorted(&listed), expected);
    }
}

/// One name that does not fit must not move the other files.
#[test]
fn a_circle_keeps_the_order_that_most_names_agree_on() {
    let last = [
        "1_a.sql",
        "2_b.sql",
        "views_2.sql",
        "10_c.sql",
        "grants.sql",
    ];
    let mut listed = last;
    listed.reverse();
    assert_eq!(sorted(&listed), last);
    let first = ["init.sql", "v2.sql", "v10.sql", "add_index_11.sql"];
    let mut listed = first;
    listed.reverse();
    assert_eq!(sorted(&listed), first);
}

#[test]
fn an_order_without_a_circle_is_unchanged() {
    let pool = [
        "1_a.sql",
        "2_m.sql",
        "10_b.sql",
        "V3__x.sql",
        "V12__c.sql",
        "R__views.sql",
        "init.sql",
        "seed_4.sql",
        "schema.sql",
        "a_11.sql",
        "sub/2.sql",
        "sub/z.sql",
    ];
    let mut unchanged = 0;
    for subset in 1_u32..1 << pool.len() {
        let files: Vec<&str> = (0..pool.len())
            .filter(|index| subset & (1 << index) != 0)
            .map(|index| pool[index])
            .collect();
        let forward = sorted(&files);
        let reversed: Vec<&str> = files.iter().rev().copied().collect();
        assert_eq!(forward, sorted(&reversed), "{files:?}");
        // Circle or not, each group keeps its own order.
        let (numbered, unnumbered): (Vec<_>, Vec<_>) = forward
            .iter()
            .cloned()
            .partition(|file| file.contains(|character: char| character.is_ascii_digit()));
        assert!(agrees_with_comparison(&numbered), "{forward:?}");
        assert!(agrees_with_comparison(&unnumbered), "{forward:?}");
        // With no circle, some file precedes all others, and so on down.
        let mut rest: Vec<String> = files.iter().map(ToString::to_string).collect();
        let mut only = Vec::new();
        while let Some(first) = rest.iter().position(|file| {
            rest.iter()
                .all(|other| file == other || cmp_sql_rel(file, other).is_lt())
        }) {
            only.push(rest.remove(first));
        }
        if rest.is_empty() {
            unchanged += 1;
            assert!(agrees_with_comparison(&only));
            assert_eq!(forward, only, "{files:?}");
        }
    }
    assert!(unchanged > 500, "{unchanged}");
}

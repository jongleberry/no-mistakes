use super::*;

fn object(entries: &[(&str, SiteArg)]) -> SiteArg {
    SiteArg::Object(
        entries
            .iter()
            .map(|(key, value)| ((*key).to_string(), value.clone()))
            .collect(),
    )
}

#[test]
fn sql_arms_stay_one_correlated_choice() {
    let left = object(&[
        ("filter", SiteArg::Imported("one".into())),
        ("plain", SiteArg::Null),
    ]);
    let right = object(&[
        ("filter", SiteArg::Imported("two".into())),
        ("plain", SiteArg::Bool(true)),
    ]);
    let SiteArg::Choice(arms) = merge_sql_choice(left, right) else {
        panic!("SQL arms must stay a choice")
    };
    assert_eq!(arms.len(), 2);
}

#[test]
fn repeated_keys_and_plain_arms_keep_the_cautious_merge() {
    let repeated = object(&[
        ("filter", SiteArg::Imported("one".into())),
        ("filter", SiteArg::Imported("two".into())),
    ]);
    let simple = object(&[("filter", SiteArg::Imported("two".into()))]);
    assert!(!matches!(
        merge_sql_choice(repeated, simple.clone()),
        SiteArg::Choice(_)
    ));
    assert_eq!(
        merge_sql_choice(simple, SiteArg::Bool(true)),
        SiteArg::Hidden
    );
}

use super::super::{ExportEnd, ExportOrigin, FollowKind};
use super::follow;
use crate::extract_model::FileFacts;
use std::collections::HashMap;
use std::path::PathBuf;

#[test]
fn missing_facts_are_the_file_where_the_search_ended() {
    let mut shop = FileFacts::default();
    shop.export_from
        .insert("parcels".into(), ("./warehouse".into(), "parcels".into()));
    let facts = HashMap::from([(PathBuf::from("/shop.ts"), shop)]);
    let followed = follow(&facts, "/shop.ts", "parcels", FollowKind::Value);
    assert_eq!(
        followed.end,
        Some(ExportEnd::NoFacts {
            file: PathBuf::from("/warehouse.ts"),
        })
    );
    assert_eq!(followed.seen, ["parcels"]);
}

#[test]
fn bound_default_follows_the_identifier_alias() {
    let file = FileFacts {
        default_export_alias: Some("riderQueue".into()),
        ..FileFacts::default()
    };
    let facts = HashMap::from([(PathBuf::from("/riders.ts"), file)]);
    let followed = follow(
        &facts,
        "/riders.ts",
        crate::facts::class_fields::BOUND_DEFAULT,
        FollowKind::Value,
    );
    assert_eq!(
        followed.end,
        Some(ExportEnd::Origin(ExportOrigin {
            file: PathBuf::from("/riders.ts"),
            binding: "riderQueue".into(),
            export: "default".into(),
        }))
    );
}

#[test]
fn a_blocked_stable_export_does_not_continue() {
    let mut file = FileFacts::default();
    file.blocked_enqueue_exports.insert("job".into());
    file.star_exports.push("./warehouse".into());
    let mut warehouse = FileFacts::default();
    warehouse.exported_values.insert("job".into());
    let facts = HashMap::from([
        (PathBuf::from("/shop.ts"), file),
        (PathBuf::from("/warehouse.ts"), warehouse),
    ]);
    let followed = follow(&facts, "/shop.ts", "job", FollowKind::Stable);
    assert_eq!(followed.end, None);
}

#[test]
fn an_explicit_stable_export_does_not_read_a_star() {
    let mut file = FileFacts::default();
    file.explicit_enqueue_exports.insert("job".into());
    file.star_exports.push("./warehouse".into());
    let mut warehouse = FileFacts::default();
    warehouse.exported_values.insert("job".into());
    warehouse
        .stable_exported_strings
        .insert("job".into(), "send".into());
    let facts = HashMap::from([
        (PathBuf::from("/shop.ts"), file),
        (PathBuf::from("/warehouse.ts"), warehouse),
    ]);
    let followed = follow(&facts, "/shop.ts", "job", FollowKind::Stable);
    assert_eq!(followed.end, None);
}

#[test]
fn exported_const_holding_namespace_member_follows_its_reexport() {
    let mut shop = FileFacts::default();
    shop.exported_values.insert("parcels".into());
    shop.string_imports.insert(
        "all.parcels".into(),
        ("./warehouse".into(), "parcels".into()),
    );
    shop.reexports
        .push(("parcels".into(), "all.parcels".into()));
    let mut warehouse = FileFacts::default();
    warehouse.exported_values.insert("parcels".into());
    let facts = HashMap::from([
        (PathBuf::from("/shop.ts"), shop),
        (PathBuf::from("/warehouse.ts"), warehouse),
    ]);
    let followed = follow(&facts, "/shop.ts", "parcels", FollowKind::Value);
    assert_eq!(
        followed.end,
        Some(ExportEnd::Origin(ExportOrigin {
            file: PathBuf::from("/warehouse.ts"),
            binding: "parcels".into(),
            export: "parcels".into(),
        }))
    );
}

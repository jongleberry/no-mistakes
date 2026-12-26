use super::super::{follow_export, ExportEnd, ExportOrigin, FollowKind};
use super::{map_resolver, Identity, MapResolver};
use crate::extract_model::FileFacts;
use std::collections::HashMap;
use std::path::{Path, PathBuf};

#[test]
fn two_star_exports_to_unread_files_report_both_unread_paths() {
    let mut shop = FileFacts::default();
    shop.star_exports.push("./one".into());
    shop.star_exports.push("./two".into());
    let facts = HashMap::from([(PathBuf::from("/shop.ts"), shop)]);
    let edges = [
        ("/shop.ts", "./one", "/one.ts"),
        ("/shop.ts", "./two", "/two.ts"),
    ];
    let map = edges
        .into_iter()
        .map(|(f, s, t)| ((PathBuf::from(f), s.to_string()), PathBuf::from(t)))
        .collect();
    let followed = follow_export(
        &facts,
        &MapResolver(map),
        &Identity,
        Path::new("/shop.ts"),
        "parcels",
        FollowKind::Value,
    );
    assert_eq!(
        followed.end,
        Some(ExportEnd::NoFacts {
            file: PathBuf::from("/one.ts"),
        })
    );
    assert_eq!(
        followed.unread,
        vec![PathBuf::from("/one.ts"), PathBuf::from("/two.ts")]
    );
}

#[test]
fn cached_origin_still_reports_conflict_across_star_branches() {
    let mut shared = FileFacts::default();
    shared.exported_values.insert("parcels".into());
    let mut other = FileFacts::default();
    other.exported_values.insert("parcels".into());
    let left = FileFacts {
        star_exports: vec!["./shared".into()],
        ..FileFacts::default()
    };
    let right = FileFacts {
        star_exports: vec!["./shared".into(), "./other".into()],
        ..FileFacts::default()
    };
    let edges = [
        ("/root.ts", "./left", "/left.ts"),
        ("/root.ts", "./right", "/right.ts"),
        ("/left.ts", "./shared", "/shared.ts"),
        ("/right.ts", "./shared", "/shared.ts"),
        ("/right.ts", "./other", "/other.ts"),
    ];
    for order in [["./left", "./right"], ["./right", "./left"]] {
        let root = FileFacts {
            star_exports: order.into_iter().map(String::from).collect(),
            ..FileFacts::default()
        };
        let facts = HashMap::from([
            (PathBuf::from("/root.ts"), root),
            (PathBuf::from("/left.ts"), left.clone()),
            (PathBuf::from("/right.ts"), right.clone()),
            (PathBuf::from("/shared.ts"), shared.clone()),
            (PathBuf::from("/other.ts"), other.clone()),
        ]);
        let followed = follow_export(
            &facts,
            &map_resolver(&edges),
            &Identity,
            Path::new("/root.ts"),
            "parcels",
            FollowKind::Value,
        );
        assert_eq!(followed.end, None, "order {order:?}: {followed:?}");
    }
}

#[test]
fn cycle_truncated_branch_does_not_hide_origin_on_other_branch() {
    let root = FileFacts {
        star_exports: vec!["./a".into(), "./b".into()],
        ..FileFacts::default()
    };
    let a = FileFacts {
        star_exports: vec!["./x".into(), "./def".into()],
        ..FileFacts::default()
    };
    let x = FileFacts {
        star_exports: vec!["./a".into()],
        ..FileFacts::default()
    };
    let b = FileFacts {
        star_exports: vec!["./x".into()],
        ..FileFacts::default()
    };
    let mut def = FileFacts::default();
    def.exported_values.insert("parcels".into());
    let facts = HashMap::from([
        (PathBuf::from("/root.ts"), root),
        (PathBuf::from("/a.ts"), a),
        (PathBuf::from("/x.ts"), x),
        (PathBuf::from("/b.ts"), b),
        (PathBuf::from("/def.ts"), def),
    ]);
    let edges = [
        ("/root.ts", "./a", "/a.ts"),
        ("/root.ts", "./b", "/b.ts"),
        ("/a.ts", "./x", "/x.ts"),
        ("/a.ts", "./def", "/def.ts"),
        ("/x.ts", "./a", "/a.ts"),
        ("/b.ts", "./x", "/x.ts"),
    ];
    let followed = follow_export(
        &facts,
        &map_resolver(&edges),
        &Identity,
        Path::new("/root.ts"),
        "parcels",
        FollowKind::Value,
    );
    assert_eq!(
        followed.end,
        Some(ExportEnd::Origin(ExportOrigin {
            file: PathBuf::from("/def.ts"),
            binding: "parcels".into(),
            export: "parcels".into(),
        }))
    );
}

use super::super::ExportEnd;
use super::{follow_export, FileFacts, FollowKind, Identity, MapResolver};
use std::collections::HashMap;
use std::path::{Path, PathBuf};

fn walk(edges: &[(&str, &str, &str, &str)], request: &str) -> Option<ExportEnd> {
    let mut facts = HashMap::<PathBuf, FileFacts>::new();
    let mut resolver = MapResolver(HashMap::new());
    for &(from, name, to, imported) in edges {
        let file = facts.entry(from.into()).or_default();
        resolver.0.insert((from.into(), to.into()), to.into());
        match imported {
            "*" => {
                file.forwarding
                    .namespace_exports
                    .insert(name.into(), to.into());
            }
            "" => file.star_exports.push(to.into()),
            _ => {
                file.export_from
                    .insert(name.into(), (to.into(), imported.into()));
            }
        }
    }
    facts
        .entry("jobs.ts".into())
        .or_default()
        .exported_values
        .insert("jobs".into());
    follow_export(
        &facts,
        &resolver,
        &Identity,
        Path::new("a.ts"),
        request,
        FollowKind::Value,
    )
    .end
}

#[test]
fn two_file_member_cycle() {
    assert_eq!(
        walk(
            &[
                ("a.ts", "a", "b.ts", "b\0inner"),
                ("b.ts", "b", "a.ts", "a\0inner")
            ],
            "a\0add"
        ),
        None
    );
}

#[test]
fn self_import_member_cycle() {
    assert_eq!(walk(&[("a.ts", "a", "a.ts", "a\0inner")], "a"), None);
}

#[test]
fn three_file_member_cycle() {
    assert_eq!(
        walk(
            &[
                ("a.ts", "a", "b.ts", "b\0inner"),
                ("b.ts", "b", "c.ts", "c"),
                ("c.ts", "c", "a.ts", "a\0inner")
            ],
            "a"
        ),
        None
    );
}

fn assert_jobs(edges: &[(&str, &str, &str, &str)], request: &str) {
    let Some(ExportEnd::Origin(origin)) = walk(edges, request) else {
        panic!("missing jobs origin")
    };
    assert_eq!(origin.file, Path::new("jobs.ts"));
    assert_eq!(origin.binding, "jobs");
}

#[test]
fn self_namespace_consumes_members() {
    assert_jobs(
        &[
            ("a.ts", "self", "a.ts", "*"),
            ("a.ts", "jobs", "jobs.ts", "jobs"),
        ],
        "self\0self\0jobs",
    );
}

#[test]
fn growing_chain_resolves_after_consuming_an_earlier_member() {
    assert_jobs(
        &[
            ("a.ts", "self", "a.ts", "*"),
            ("a.ts", "grow", "b.ts", "ns\0self\0outgrow"),
            ("b.ts", "ns", "a.ts", "*"),
            ("a.ts", "outgrow", "jobs.ts", "jobs"),
        ],
        "self\0grow",
    );
}

#[test]
fn star_sibling_still_resolves() {
    assert_jobs(
        &[
            ("a.ts", "*", "b.ts", ""),
            ("b.ts", "jobs", "a.ts", "jobs\0inner"),
            ("a.ts", "*", "jobs.ts", ""),
        ],
        "jobs",
    );
}

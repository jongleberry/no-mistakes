use super::super::tests::fixture;
use super::skipped_folder;
use no_mistakes_core::codebase::ts_resolver::normalize_path;
use std::path::Path;

fn folder(project: &str, entries: &[&str], path: &str) -> Option<(String, Option<String>)> {
    let entries: Vec<String> = entries.iter().map(ToString::to_string).collect();
    let root = Path::new("/repo");
    skipped_folder(root, Path::new(project), &entries, Path::new(path))
}

fn named(folder: &str, entry: Option<&str>) -> Option<(String, Option<String>)> {
    Some((folder.to_string(), entry.map(ToString::to_string)))
}

#[test]
fn a_skipped_folder_is_named_with_the_entry_that_skips_it() {
    let story = "/repo/web/gen/ui/Card.stories.tsx";
    assert_eq!(
        folder("/repo", &["gen"], story),
        named("web/gen", Some("gen"))
    );
    assert_eq!(
        folder("/repo", &["other", "./web/gen/"], story),
        named("web/gen", Some("./web/gen/"))
    );
    assert_eq!(
        folder("/repo", &["gen/ui", "Card.stories.tsx"], story),
        None
    );
    assert_eq!(
        folder("/repo", &["gen"], "/elsewhere/gen/Card.stories.tsx"),
        None
    );
}

#[test]
fn a_built_in_folder_has_no_entry_unless_one_names_it() {
    let story = "/repo/web/dist/Card.stories.js";
    assert_eq!(folder("/repo", &[], story), named("web/dist", None));
    assert_eq!(
        folder("/repo", &["dist"], story),
        named("web/dist", Some("dist"))
    );
}

#[test]
fn a_folder_below_a_project_in_a_skipped_folder_is_named_first() {
    assert_eq!(
        folder(
            "/repo/gen/web",
            &["gen", "old"],
            "/repo/gen/web/old/Card.stories.tsx"
        ),
        named("gen/web/old", Some("old"))
    );
    assert_eq!(
        folder(
            "/repo/gen/web",
            &["gen"],
            "/repo/gen/web/ui/Card.stories.tsx"
        ),
        named("gen", Some("gen"))
    );
}

/// The rule's own discovery reads both forms of an entry.
#[test]
fn a_name_and_a_path_entry_give_the_same_results() {
    let root = normalize_path(&fixture("skipped-stories"));
    let results = |form: &str, policy: &str| {
        let file = format!("skipped-stories-{form}{policy}.yml");
        let path = root.join("../../configs").join(file);
        let config = no_mistakes_core::config::v2::load_v2_config(&root, Some(&path)).unwrap();
        let findings = super::super::check(&root, &config, None).unwrap();
        findings
            .into_iter()
            .map(|finding| (finding.file, finding.target, finding.message))
            .collect::<Vec<_>>()
    };
    let by_name = results("name", "");
    let [(file, target, message)] = by_name.as_slice() else {
        panic!("one result expected: {by_name:?}");
    };
    assert_eq!(file, "web/Card.tsx");
    assert_eq!(target.as_deref(), Some("unanalyzable"));
    assert!(message.contains("`web/gen` (`filesystem.skipDirectories` entry `gen`)"));

    let by_path = results("path", "");
    let expected = message.replace("entry `gen`", "entry `web/gen`");
    assert_eq!(by_path, [(file.clone(), target.clone(), expected)]);
    for policy in ["-advise", "-ignore"] {
        assert!(results("name", policy).is_empty());
        assert!(results("path", policy).is_empty());
    }
}

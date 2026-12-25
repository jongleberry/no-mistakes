use super::*;
use std::collections::BTreeSet;
use std::path::PathBuf;

fn root() -> PathBuf {
    crate::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-cases/ast-snippets/ts-process-spawn/launch-forms"),
    )
}

fn launched(name: &str) -> Vec<String> {
    let root = root();
    let path = root.join(name);
    let source = std::fs::read_to_string(&path).expect("launch fixture must be readable");
    // Only project files count, as in the graph: `/bin/bash` is not one.
    let visible: std::collections::HashSet<PathBuf> =
        crate::codebase::ts_source::discover_visible_paths(&root)
            .into_iter()
            .collect();
    let entries: BTreeSet<String> =
        extract_spawn_edges_from_visible(&source, &path, &root, &visible)
            .iter()
            .map(|edge| {
                let entry = edge.entry.strip_prefix(&root).unwrap();
                entry.to_string_lossy().into_owned()
            })
            .collect();
    entries.into_iter().collect()
}

/// Every existing file the fixture names under `s/`, apart from the `q-` ones,
/// which a launch must leave out.
fn linked_names(name: &str) -> Vec<String> {
    let root = root();
    let source = std::fs::read_to_string(root.join(name)).unwrap();
    let names: BTreeSet<String> = source
        .split(['"', '\'', '`', ' ', '='])
        .filter_map(|word| word.find("s/").map(|start| &word[start..]))
        .filter(|path| !path.starts_with("s/q-"))
        .flat_map(|path| [path.to_string(), format!("apps/site/{path}")])
        .filter(|path| root.join(path).is_file())
        .collect();
    names.into_iter().collect()
}

#[test]
fn array_and_synchronous_launches_link_their_scripts() {
    assert_eq!(launched("argv.mts"), linked_names("argv.mts"));
    assert_eq!(launched("argv.mts").len(), 24);
}

#[test]
fn every_runtime_and_package_runner_links_its_script() {
    assert_eq!(launched("runtimes.mts"), linked_names("runtimes.mts"));
    assert_eq!(launched("runtimes.mts").len(), 62);
}

#[test]
fn bun_arrays_keep_links_behind_unreadable_words() {
    assert_eq!(launched("bun-arrays.mts"), linked_names("bun-arrays.mts"));
    assert_eq!(launched("bun-arrays.mts").len(), 24);
}

#[test]
fn launches_that_cannot_be_read_link_nothing() {
    assert_eq!(launched("quiet.mts"), Vec::<String>::new());
}

#[test]
fn launches_are_found_in_every_position() {
    assert_eq!(launched("reach.mts"), linked_names("reach.mts"));
    assert_eq!(launched("reach.mts").len(), 15);
}

#[test]
fn launchers_passed_in_link_and_shadowed_bun_does_not() {
    assert_eq!(launched("shadowed.mts"), linked_names("shadowed.mts"));
    assert_eq!(launched("shadowed.mts").len(), 4);
}

#[test]
fn web_server_links_the_script_and_its_preload() {
    assert_eq!(
        launched("playwright.config.mts"),
        vec!["s/web-preload.mjs", "s/web-server.mjs"]
    );
}

#[test]
fn bun_arrays_keep_links_behind_wrappers_and_unknown_flag_values() {
    assert_eq!(launched("wrapped.mts"), linked_names("wrapped.mts"));
    assert_eq!(launched("wrapped.mts").len(), 24);
}

#[test]
fn each_package_runner_skips_its_own_flag_values() {
    assert_eq!(launched("runners.mts"), linked_names("runners.mts"));
    assert_eq!(launched("runners.mts").len(), 11);
}

#[test]
fn subcommands_that_run_a_file_link_it() {
    assert_eq!(launched("subcommands.mts"), linked_names("subcommands.mts"));
    assert_eq!(launched("subcommands.mts").len(), 18);
}

#[test]
fn a_folder_flag_moves_every_file_of_the_launch() {
    let moved: Vec<String> = crate::codebase::ts_source::discover_visible_paths(&root())
        .into_iter()
        .filter_map(|path| Some(path.strip_prefix(root()).ok()?.to_str()?.to_string()))
        .filter(|path| path.starts_with("s/moved/"))
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect();
    assert_eq!(launched("folders.mts"), moved);
    assert_eq!(moved.len(), 22);
}

#[test]
fn an_unreadable_folder_links_nothing() {
    assert_eq!(launched("folders-unreadable.mts"), Vec::<String>::new());
}

#[test]
fn a_folder_ends_with_its_command_and_a_dotenv_file_is_no_script() {
    assert_eq!(launched("operators.mts"), linked_names("operators.mts"));
    assert_eq!(launched("operators.mts").len(), 11);
}

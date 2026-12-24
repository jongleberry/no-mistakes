use super::*;

#[test]
fn absent_dependabot_updates_and_cooldown_have_distinct_meanings() {
    let root = fixture("cooldown-shapes");
    let paths = [root.join("no-updates.yml"), root.join("no-cooldown.yml")];
    let sources = crate::codebase::rules::source_store_for_files(&paths);
    let cooldowns = |path| dependabot::npm_cooldowns(&sources, path).unwrap();
    assert!(cooldowns(&paths[0]).is_empty());
    // An npm update with no cooldown is present, with an empty exclusion list.
    let [cooldown] = &cooldowns(&paths[1])[..] else {
        panic!("one npm entry covers the root");
    };
    assert!(cooldown.exclude.is_empty());
    assert_eq!(sources.physical_read_count(), 2);
}

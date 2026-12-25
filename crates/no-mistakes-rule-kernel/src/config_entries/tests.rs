use super::{ConfigEntries, Entry};

#[test]
fn stale_entries_use_the_located_config_line() {
    let entries = ConfigEntries::new(|option, entry| match entry {
        Entry::Item(index) => (format!("{option}.yml"), index + 10),
        Entry::Key(key) => (format!("{option}.{key}.yml"), 5),
        Entry::Nested { index, list, item } => (format!("{option}.{index}.{list}.yml"), item),
    });

    let finding = entries.stale("postgres-fk-index", "allowedColumns", 2, "comments.old_id");

    assert_eq!(finding.file, "allowedColumns.yml");
    assert_eq!(finding.line, 12);
    assert_eq!(
        finding.message,
        "stale postgres-fk-index allowedColumns entry: comments.old_id; nothing needs it, so remove the entry"
    );
    assert_eq!(finding.target.as_deref(), Some("comments.old_id"));

    let keyed = entries.finding(
        "rule",
        ("map", Entry::Key("a")),
        String::new(),
        String::new(),
    );
    assert_eq!((keyed.file.as_str(), keyed.line), ("map.a.yml", 5));
}

#[test]
fn a_config_without_a_loaded_path_keeps_the_default_location() {
    let entries = ConfigEntries::default();

    let finding = entries.stale("postgres-fk-index", "allowedTables", 3, "ghosts");

    assert_eq!(
        (finding.file.as_str(), finding.line),
        (".no-mistakes.yml", 1)
    );
    assert_eq!(format!("{entries:?}"), "ConfigEntries");
}

use super::project_ext;

fn reaches_read_row(source: &str, extension: &str) {
    let findings = project_ext(source, extension);
    assert!(
        findings
            .iter()
            .any(|finding| finding.message.contains("read_row")),
        "{extension}: {findings:#?}"
    );
}

#[test]
fn ruby_top_level_loops_scope_resolution_and_repeated_locals() {
    reaches_read_row(
        "example.store.read_row(0)\nrow = 1\nrow = 2\nfor item in [1, 2]\n  Example::Store.read_row(item)\n  example.store.read_row(item)\n  row\nend\n",
        "rb",
    );
}

#[test]
fn python_annotations_are_not_executed_and_dict_comprehension_keys_are() {
    let annotated = project_ext(
        "def load(items):\n    for item in items:\n        value: example.store.read_row(int) = item\n",
        "py",
    );
    assert!(annotated.is_empty(), "{annotated:#?}");
    reaches_read_row(
        "def load(items):\n    return {item: example.store.read_row(item) for item in items}\n",
        "py",
    );
}

#[test]
fn rust_item_macros_and_field_callees_are_recorded() {
    reaches_read_row(
        "thread_local! {\n    static CACHE: u8 = 0;\n}\nmacro_rules! noop {\n    () => {};\n}\nfn load(items: &[&str]) {\n    for item in items {\n        (make().handler)(item);\n        example.store.read_row(item);\n    }\n}\n",
        "rs",
    );
}

#[test]
fn collection_callbacks_select_the_callback_argument() {
    reaches_read_row(
        "<?php\nfunction load($rows) {\n    array_filter($rows, fn($row) => example\\store::read_row($row));\n}\n",
        "php",
    );
    reaches_read_row(
        "void Load(string[] items) {\n    items.Aggregate(0, (acc, item) => example.store.read_row(item));\n}\n",
        "cs",
    );
}

#[test]
fn elixir_keyword_comprehensions_and_dynamic_targets() {
    let findings = project_ext(
        "defmodule Worker do\n  def run(items) do\n    for item <- items, do: example.store.read_row(item)\n    for item <- items, do: handler.(item)\n  end\nend\n",
        "ex",
    );
    assert!(
        findings
            .iter()
            .any(|finding| finding.message.contains("read_row")),
        "{findings:#?}"
    );
    assert!(
        findings
            .iter()
            .any(|finding| finding.message.contains("<expr>")),
        "{findings:#?}"
    );
}

#[test]
fn nested_local_functions_and_c_style_loops_keep_their_scope() {
    let nested = project_ext(
        "fun load(items: List<String>) {\n    fun fetch(item: String) {\n        example.store.read_row(item)\n    }\n    for (item in items) {\n        fetch(item)\n    }\n}\n",
        "kt",
    );
    assert!(
        nested
            .iter()
            .any(|finding| finding.message.contains("`fetch` has no proven target")),
        "{nested:#?}"
    );
    reaches_read_row(
        "func load(n int) {\n    for i := 0; i < n; i++ {\n        example.store.read_row(i)\n    }\n}\n",
        "go",
    );
    reaches_read_row(
        "void fetch(String item, [int extra = 0]) {\n  example.store.read_row(item);\n}\n\nvoid load(List items) {\n  for (final item in items) {\n    fetch(item);\n  }\n}\n",
        "dart",
    );
}

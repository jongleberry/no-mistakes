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
fn python_module_annotations_and_imported_reduce_are_executed() {
    reaches_read_row(
        "for item in [1, 2]:\n    value: example.store.read_row(item) = item\n",
        "py",
    );
    reaches_read_row(
        "from functools import reduce\ndef load(rows):\n    return reduce(lambda acc, row: example.store.read_row(row), rows)\n",
        "py",
    );
    reaches_read_row(
        "import functools\ndef load(rows):\n    return functools.reduce(lambda acc, row: example.store.read_row(row), rows)\n",
        "py",
    );
    let shadowed = project_ext(
        "def run(functools, rows):\n    functools.reduce(lambda acc, row: example.store.read_row(row), rows)\n",
        "py",
    );
    assert!(
        shadowed.iter().all(|finding| !finding.causes.is_empty()),
        "{shadowed:#?}"
    );
}

#[test]
fn java_compact_constructors_and_elixir_macros_are_not_per_item_bodies() {
    let record = project_ext(
        "class W {\n  void load(int[] xs) {\n    for (int x : xs) {\n      record Deferred(int value) {\n        Deferred { example.store.read_row(value); }\n      }\n    }\n  }\n}\n",
        "java",
    );
    assert!(record.is_empty(), "{record:#?}");
    let macro_body = project_ext(
        "defmacrop fetch(_), do: Example.Store.read_row(:literal)\nfor item <- [1, 2], do: fetch(item)\n",
        "ex",
    );
    assert!(
        macro_body.iter().all(|f| !f.message.contains("read_row")),
        "{macro_body:#?}"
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
    reaches_read_row(
        "void Load(string[] items) {\n    System.Array.ForEach(items, item => example.store.read_row(item));\n}\n",
        "cs",
    );
    reaches_read_row(
        "void Load(List<string> items) {\n    items.ForEach(item => example.store.read_row(item));\n}\n",
        "cs",
    );
}

#[test]
fn php_first_class_callable_creation_is_not_a_call() {
    let created = project_ext(
        "<?php\nfunction load($items) {\n    foreach ($items as $item) {\n        $callback = \\example\\store::read_row(...);\n    }\n}\n",
        "php",
    );
    assert!(created.is_empty(), "{created:#?}");
    reaches_read_row(
        "<?php\nfunction load($items) {\n    foreach ($items as $item) {\n        \\example\\store::read_row($item);\n    }\n}\n",
        "php",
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

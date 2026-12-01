use super::project_ext;

fn has_unresolved_dispatch(findings: &[crate::codebase::rules::RuleFinding]) -> bool {
    findings.iter().any(|finding| {
        finding
            .causes
            .first()
            .is_some_and(|cause| cause.kind == "unresolved-dispatch")
    })
}

#[test]
fn ruby_helper_with_a_bare_unknown_call_is_unproven_not_clean() {
    let findings = project_ext(
        "def helper\n  unknown_query\nend\n\ndef load(items)\n  for item in items\n    helper\n  end\nend\n",
        "rb",
    );
    assert!(has_unresolved_dispatch(&findings), "{findings:#?}");
}

#[test]
fn swift_do_catch_is_not_a_loop_but_repeat_while_is() {
    let do_catch = project_ext(
        "func load(id: String) {\n    do {\n        let row = try example.store.read_row(id)\n    } catch {\n    }\n}\n",
        "swift",
    );
    assert!(do_catch.is_empty(), "{do_catch:#?}");

    let repeated = project_ext(
        "func load(id: String) {\n    repeat {\n        let row = example.store.read_row(id)\n    } while ready(id)\n}\n",
        "swift",
    );
    assert!(
        repeated
            .iter()
            .any(|finding| finding.message.contains("read_row")),
        "{repeated:#?}"
    );
}

#[test]
fn ruby_and_elixir_else_branches_do_not_extend_the_loop() {
    let ruby = project_ext(
        "def load(items)\n  items.each do |item|\n    if ready(item)\n      next\n    elsif other(item)\n      next\n    else\n      next\n    end\n  end\n  example.store.read_row(1)\nend\n",
        "rb",
    );
    assert!(
        ruby.iter()
            .all(|finding| !finding.message.contains("read_row")),
        "{ruby:#?}"
    );

    let elixir = project_ext(
        "def load(items) do\n  Enum.each(items, fn item ->\n    if ready(item) do\n      :ok\n    else\n      :ok\n    end\n  end)\n  example.store.read_row(1)\nend\n",
        "ex",
    );
    assert!(
        elixir
            .iter()
            .all(|finding| !finding.message.contains("read_row")),
        "{elixir:#?}"
    );
}

#[test]
fn dotted_receivers_are_unresolved_dispatch_not_clean() {
    for (extension, source, callees) in [
        (
            "py",
            "def load(items):\n    for item in items:\n        self.db.query(item)\n        other.mod.call(item)\n",
            ["self.db.query", "other.mod.call"],
        ),
        (
            "rb",
            "def load(items)\n  for item in items\n    self.db.query(item)\n    other.mod.call(item)\n  end\nend\n",
            ["self.db.query", "other.mod.call"],
        ),
        (
            "go",
            "func load(items []string) {\n    for _, item := range items {\n        s.db.Query(item)\n        other.mod.Call(item)\n    }\n}\n",
            ["s.db.Query", "other.mod.Call"],
        ),
    ] {
        let findings = project_ext(source, extension);
        for callee in callees {
            assert!(
                findings.iter().any(|finding| {
                    finding.import.as_deref() == Some(callee)
                        && finding
                            .causes
                            .first()
                            .is_some_and(|cause| cause.kind == "unresolved-dispatch")
                }),
                "{extension} {callee}: {findings:#?}"
            );
        }
    }
}

#[test]
fn go_methods_keep_their_name_and_foreach_lambdas_are_not_functions() {
    let go = project_ext(
        "func (s *Store) fetch(item string) {\n    example.store.read_row(item)\n}\n\nfunc load(s *Store, items []string) {\n    for _, item := range items {\n        s.fetch(item)\n    }\n}\n",
        "go",
    );
    assert!(
        go.iter().all(|finding| !finding.message.contains("func →")),
        "{go:#?}"
    );
    assert!(
        go.iter().any(|finding| {
            finding.import.as_deref() == Some("s.fetch")
                && finding
                    .causes
                    .first()
                    .is_some_and(|cause| cause.kind == "unresolved-dispatch")
        }),
        "{go:#?}"
    );
    let kotlin = project_ext(
        "fun load(items: List<String>) {\n    items.forEach { item -> example.store.read_row(item) }\n}\n",
        "kt",
    );
    assert!(
        kotlin
            .iter()
            .any(|finding| finding.message.contains("read_row")),
        "{kotlin:#?}"
    );
}

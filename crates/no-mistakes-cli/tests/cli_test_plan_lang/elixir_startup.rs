use super::{fixture, plan, selected_files};

#[test]
fn elixir_startup_reaches_only_tests_in_the_loading_app() {
    let root = fixture("elixir-startup");
    let startup = plan("elixir", &root, "test/support/tint.exs");
    assert_eq!(startup["fallback_triggered"], false);
    assert_eq!(
        selected_files(&startup),
        [
            "test/doc_test.exs",
            "test/normal_test.exs",
            "test/one_test.exs",
            "test/two_test.exs"
        ]
    );
    let blue = plan("elixir", &root, "lib/blue.ex");
    assert_eq!(blue["fallback_triggered"], false);
    assert_eq!(
        selected_files(&blue),
        [
            "test/doc_test.exs",
            "test/normal_test.exs",
            "test/two_test.exs"
        ]
    );
}

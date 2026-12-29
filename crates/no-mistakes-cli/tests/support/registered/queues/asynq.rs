use no_mistakes_register_ops::queues::transaction::asynq::input;

fn input_fixture() -> tempfile::TempDir {
    let fixture = crate::test_support::rule_fixture_root("queue-no-enqueue-in-transaction")
        .with_file_name("go-input");
    crate::test_support::materialize_saved_fixture(&fixture)
}

mod tests;

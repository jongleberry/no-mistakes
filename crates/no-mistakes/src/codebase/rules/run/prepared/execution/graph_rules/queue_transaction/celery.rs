use crate::codebase::rules::rule_set::registration::queues::transaction::celery::{collect, input};

fn input_fixture() -> tempfile::TempDir {
    let fixture = crate::test_support::rule_fixture_root("queue-no-enqueue-in-transaction")
        .with_file_name("python-input");
    crate::test_support::materialize_saved_fixture(&fixture)
}

mod tests;

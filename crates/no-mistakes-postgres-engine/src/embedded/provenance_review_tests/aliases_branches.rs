use super::{assert_sites, scoped_options, site, EmbeddedSqlOptions};

fn dynamic_executor(file: &str, executor: &str, line: u32, expression: &'static str) {
    let options = EmbeddedSqlOptions::configured("@example/db", &[executor.into()]);
    assert_sites(file, &options, &[site(line, expression, None)]);
}

#[test]
fn mutable_alias_branches_unknown_rebind_and_identity_assignment_are_sound() {
    assert_sites(
        "review-alias-branches.ts",
        &scoped_options(),
        &[
            site(8, "first.query('SELECT id FROM branch_first')", None),
            site(9, "other.query('SELECT id FROM branch_other')", None),
            site(
                10,
                "third.query('SELECT id FROM branch_third')",
                Some("SELECT id FROM branch_third"),
            ),
            site(17, "first.query('SELECT id FROM opaque_first')", None),
            site(
                22,
                "tx.query('SELECT id FROM self_assignment')",
                Some("SELECT id FROM self_assignment"),
            ),
            site(29, "first.query('SELECT id FROM loop_first')", None),
            site(30, "other.query('SELECT id FROM loop_other')", None),
        ],
    );
}

#[test]
fn object_assign_on_an_imported_executor_is_unanalyzable() {
    dynamic_executor(
        "review-imported-pool-indirect-write-assign.ts",
        "p2",
        5,
        "p2.query(\"SELECT id FROM users WHERE x = 2\")",
    );
}

#[test]
fn define_property_on_an_imported_executor_is_unanalyzable() {
    dynamic_executor(
        "review-imported-pool-indirect-write-define.ts",
        "p6",
        5,
        "p6.query(\"SELECT id FROM users WHERE x = 6\")",
    );
}

#[test]
fn same_file_helper_query_write_is_unanalyzable() {
    dynamic_executor(
        "review-imported-pool-indirect-write-helper.ts",
        "p5",
        9,
        "p5.query(\"SELECT id FROM users WHERE x = 5\")",
    );
}

#[test]
fn holder_object_query_write_is_unanalyzable() {
    dynamic_executor(
        "review-imported-pool-indirect-write-holder.ts",
        "pool",
        5,
        "pool.query(\"SELECT id FROM users WHERE x = 1\")",
    );
}

#[test]
fn returned_import_query_write_is_unanalyzable() {
    dynamic_executor(
        "review-imported-pool-indirect-write-getter.ts",
        "p2",
        9,
        "p2.query(\"SELECT id FROM users WHERE x = 2\")",
    );
}

#[test]
fn aliased_same_file_writer_is_unanalyzable() {
    dynamic_executor(
        "review-imported-pool-indirect-write-fn-alias.ts",
        "p2",
        10,
        "p2.query(\"SELECT id FROM users WHERE x = 1\")",
    );
}

#[test]
fn assigned_same_file_writer_is_unanalyzable() {
    dynamic_executor(
        "review-imported-pool-indirect-write-assigned-fn.ts",
        "p3",
        10,
        "p3.query(\"SELECT id FROM users WHERE x = 1\")",
    );
}

#[test]
fn destructured_assign_is_unanalyzable() {
    dynamic_executor(
        "review-imported-pool-indirect-write-destructured-assign.ts",
        "p4",
        7,
        "p4.query(\"SELECT id FROM users WHERE x = 1\")",
    );
}

#[test]
fn parameter_callback_is_unanalyzable() {
    dynamic_executor(
        "review-imported-pool-indirect-write-callback.ts",
        "p5",
        9,
        "p5.query(\"SELECT id FROM users WHERE x = 1\")",
    );
}

#[test]
fn overload_implementation_query_write_is_unanalyzable() {
    dynamic_executor(
        "review-imported-pool-indirect-write-overload.ts",
        "p6",
        11,
        "p6.query(\"SELECT id FROM users WHERE x = 1\")",
    );
}

#[test]
fn same_file_function_hides_an_imported_name() {
    dynamic_executor(
        "review-imported-pool-indirect-write-shadow.ts",
        "p7",
        10,
        "p7.query(\"SELECT id FROM users WHERE x = 1\")",
    );
}

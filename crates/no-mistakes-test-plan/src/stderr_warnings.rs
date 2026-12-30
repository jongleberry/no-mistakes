use no_mistakes_core::tests::Warning;

/// For the formats that have no field for warnings.
#[doc(hidden)]
pub fn print(warnings: &[Warning]) {
    for warning in warnings {
        if warning.belongs_on_stderr() {
            eprintln!("warning: {}: {}", warning.file, warning.message);
        }
    }
}

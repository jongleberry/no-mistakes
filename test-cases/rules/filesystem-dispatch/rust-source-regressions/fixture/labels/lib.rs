#[cfg_attr(unix, allow(dead_code))]
fn archive_label() {}

#[cfg_attr(true, cfg_attr(target_pointer_width = "64", allow(unused_variables)))]
fn print_label() {}

#[cfg_attr(unix, expect(unused_variables))]
fn sort_labels() {}

#[cfg(test,)]
mod label_checks {}

#[cfg(all(test))]
fn optional_check() {}

#[cfg(test,)]
mod tests;

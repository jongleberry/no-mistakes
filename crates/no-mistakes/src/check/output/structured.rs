use crate::check_runner::{self, CheckResults};
use no_mistakes::cli::{json_string, yaml_string};
use std::fmt::Write;

pub(super) fn print(results: &CheckResults, yaml: bool) {
    let report = check_runner::json_value(results);
    if yaml {
        let output = yaml_string(&report);
        if !output.contains("##[")
            && !output
                .lines()
                .any(|line| line.trim_start().starts_with("::"))
        {
            println!("{output}");
            return;
        }
        // JSON is valid YAML 1.2; its quoted scalars retain their decoded values.
    }
    // Modern commands must start a line. The compact report begins with '{'.
    let output = json_string(&report).replace("##[", r"\u0023#[");
    if yaml {
        println!("{}", escape_flow_scalars(&output));
    } else {
        println!("{output}");
    }
}

fn escape_flow_scalars(json: &str) -> String {
    let mut escaped = String::with_capacity(json.len());
    for character in json.chars() {
        if no_mistakes::text::should_escape(character)
            || matches!(character, '\u{FFFE}' | '\u{FFFF}')
        {
            write!(escaped, "\\u{:04x}", u32::from(character))
                .expect("writing to a String is infallible");
        } else {
            escaped.push(character);
        }
    }
    escaped
}

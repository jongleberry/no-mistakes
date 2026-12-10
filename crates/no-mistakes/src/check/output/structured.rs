use crate::check_runner::{self, CheckResults};
use no_mistakes::cli::{json_string, yaml_string};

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
    let output = json_string(&report)
        .replace("##[", r"\u0023#[")
        .replace("::", r"\u003a:");
    println!("{output}");
}

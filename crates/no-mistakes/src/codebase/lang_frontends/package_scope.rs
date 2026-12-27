//! A language that was never enabled cannot prove the absence of edges.
use crate::config::v2::NoMistakesConfig;
use std::path::Path;

pub(crate) fn gap(root: &Path, config: &NoMistakesConfig, file: &Path) -> Option<String> {
    let tests = &config.tests;
    let (setting, entries) = match file.extension()?.to_str()? {
        "py" => ("python.packages", &tests.python.packages),
        "go" => ("go.modules", &tests.go.modules),
        "rb" => ("rails.apps", &tests.rails.apps),
        "php" => ("php.apps", &tests.php.apps),
        "rs" => ("rust.packages", &tests.rust.packages),
        "java" => ("java.packages", &tests.java.packages),
        "kt" => ("kotlin.packages", &tests.kotlin.packages),
        "ex" | "exs" => ("elixir.apps", &tests.elixir.apps),
        "dart" => ("dart.packages", &tests.dart.packages),
        _ => return None,
    };
    let roots = super::configured_roots(root, entries);
    if roots.iter().any(|dir| file.starts_with(dir)) {
        return None;
    }
    Some(format!("Language dependencies are incomplete for this file. Add its containing project to tests.{setting}"))
}

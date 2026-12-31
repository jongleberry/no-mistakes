use std::path::Path;

pub fn slash_path(path: &str) -> String {
    no_mistakes_invocation::RepoPath::slash_portable_display(Path::new(path))
}

pub fn normalize_config_path(path: &str) -> String {
    let mut path = slash_path(path);
    while let Some(rest) = path.strip_prefix("./") {
        path = rest.to_string();
    }
    if path == "." {
        String::new()
    } else {
        path
    }
}

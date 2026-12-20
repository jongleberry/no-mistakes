/// Only a static project invocation can establish whole-project coverage.
/// Positional inputs narrow the check even when a project is also specified.
pub(super) fn project_argument(arguments: &[String]) -> Option<(Option<&str>, bool)> {
    let (subcommand, flags) = arguments.split_first()?;
    if subcommand != "check" {
        return None;
    }
    let mut flags = flags.iter().map(String::as_str);
    let mut project = None;
    let mut build = false;
    while let Some(flag) = flags.next() {
        let value = match flag {
            "-b" | "--build" => {
                build = true;
                continue;
            }
            "-i" | "--no-pretty" => continue,
            "--threads" => {
                flags.next()?.parse::<usize>().ok()?;
                continue;
            }
            "-p" | "--project" => flags.next()?,
            _ if flag.starts_with("--threads=") => {
                flag.strip_prefix("--threads=")?.parse::<usize>().ok()?;
                continue;
            }
            _ => flag
                .strip_prefix("-p=")
                .or_else(|| flag.strip_prefix("--project="))?,
        };
        if value.is_empty() || value.starts_with('-') || project.replace(value).is_some() {
            return None;
        }
    }
    Some((project, build))
}

pub(super) fn projects(
    arguments: &[String],
    cwd: &str,
    graph: Option<&crate::no_check::References>,
) -> Vec<String> {
    let Some((project, build)) = project_argument(arguments) else {
        return Vec::new();
    };
    let Some(mut path) = super::join_relative(cwd, project.unwrap_or("tsconfig.json")) else {
        return Vec::new();
    };
    let Some(graph) = graph else {
        return vec![path];
    };
    if project.is_none() {
        let mut dir = cwd;
        while !graph.contains_key(&path) && dir != "." {
            dir = dir.rsplit_once('/').map_or(".", |(parent, _)| parent);
            path = super::join_relative(dir, "tsconfig.json").expect("normalized ancestor");
        }
    }
    if !build {
        return vec![path];
    }
    let mut pending = vec![path];
    let mut seen = std::collections::BTreeSet::new();
    while let Some(mut path) = pending.pop() {
        if !graph.contains_key(&path) {
            let Some(config) = super::join_relative(&path, "tsconfig.json") else {
                continue;
            };
            path = config;
        }
        if let Some(children) = graph.get(&path) {
            if seen.insert(path) {
                pending.extend(children.iter().cloned());
            }
        }
    }
    seen.into_iter().collect()
}

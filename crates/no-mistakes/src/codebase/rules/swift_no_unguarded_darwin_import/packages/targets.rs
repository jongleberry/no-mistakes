use super::manifest;
use crate::codebase::swift::tools_version_directive;
use crate::codebase::ts_resolver::normalize_path;
use rustc_hash::FxHashSet;
use std::path::{Path, PathBuf};

pub(super) struct ParsedTarget {
    pub(super) is_test: bool,
    pub(super) root: PathBuf,
    excludes: Vec<PathBuf>,
    sources: Option<Vec<PathBuf>>,
}

impl ParsedTarget {
    pub(super) fn contains(&self, path: &Path) -> bool {
        if !path.starts_with(&self.root) {
            return false;
        }
        if self
            .excludes
            .iter()
            .any(|excluded| path == excluded || path.starts_with(excluded))
        {
            return false;
        }
        self.sources.as_ref().is_none_or(|sources| {
            sources
                .iter()
                .any(|source| path == source || path.starts_with(source))
        })
    }
}

pub(super) fn parse_targets(
    package_root: &Path,
    body: &str,
    source: &str,
    directories: &FxHashSet<&Path>,
) -> (Vec<ParsedTarget>, bool) {
    let Some(expr) = manifest::top_level_label_value(body, "targets") else {
        return (Vec::new(), false);
    };
    let Some(items_body) = manifest::array_body(expr) else {
        return (Vec::new(), true);
    };
    let calls: Vec<_> = manifest::split_top_level_items(items_body)
        .into_iter()
        .map(manifest::call_name_and_args)
        .collect();
    let test_parent = ["Tests", "Sources", "Source", "src", "srcs"]
        .into_iter()
        .map(|dir| package_root.join(dir))
        .find(|dir| directories.contains(dir.as_path()))
        .unwrap_or_else(|| package_root.join("Tests"));
    let allow_test_parent = calls.iter().all(Option::is_some)
        && calls
            .iter()
            .flatten()
            .filter(|(kind, _)| *kind == "testTarget")
            .count()
            == 1
        && supports_single_target_root(source);
    let mut targets = Vec::new();
    let mut uncertain = false;
    for call in calls {
        match parse_target(
            package_root,
            call,
            &test_parent,
            allow_test_parent,
            directories,
        ) {
            TargetParse::Targets(found) => targets.extend(found),
            TargetParse::SkipBinary => {}
            TargetParse::Uncertain => uncertain = true,
        }
    }
    (targets, uncertain)
}

enum TargetParse {
    Targets(Vec<ParsedTarget>),
    SkipBinary,
    Uncertain,
}

fn parse_target(
    package_root: &Path,
    call: Option<(&str, &str)>,
    test_parent: &Path,
    allow_test_parent: bool,
    directories: &FxHashSet<&Path>,
) -> TargetParse {
    let Some((kind, args)) = call else {
        return TargetParse::Uncertain;
    };
    let (is_test, default_dirs): (bool, &[&str]) = match kind {
        "testTarget" => (true, &[]),
        "target" | "executableTarget" | "macro" | "systemLibrary" => {
            (false, &["Sources", "Source", "src", "srcs"])
        }
        "plugin" => (false, &["Plugins"]),
        "binaryTarget" => return TargetParse::SkipBinary,
        _ => return TargetParse::Uncertain,
    };
    let Some(name) =
        manifest::top_level_label_value(args, "name").and_then(manifest::static_string_literal)
    else {
        return TargetParse::Uncertain;
    };
    let rel_paths: Vec<PathBuf> = match manifest::top_level_label_value(args, "path") {
        Some(expr) => match manifest::static_string_literal(expr) {
            Some(path) => vec![package_root.join(path)],
            None => return TargetParse::Uncertain,
        },
        None if is_test => {
            let named = test_parent.join(name);
            if allow_test_parent && !directories.contains(named.as_path()) {
                vec![test_parent.to_path_buf()]
            } else {
                vec![named]
            }
        }
        None => default_dirs
            .iter()
            .map(|dir| package_root.join(dir).join(&name))
            .collect(),
    };
    let mut targets = Vec::new();
    for path in rel_paths {
        let root = normalize_path(&path);
        let Some(excludes) = parse_optional_paths(args, "exclude", &root) else {
            return TargetParse::Uncertain;
        };
        let Some(sources) = parse_optional_paths(args, "sources", &root) else {
            return TargetParse::Uncertain;
        };
        targets.push(ParsedTarget {
            is_test,
            root,
            excludes: excludes.unwrap_or_default(),
            sources,
        });
    }
    TargetParse::Targets(targets)
}

fn parse_optional_paths(args: &str, label: &str, root: &Path) -> Option<Option<Vec<PathBuf>>> {
    match manifest::top_level_label_value(args, label) {
        Some(expr) => manifest::static_string_array(expr).map(|items| {
            Some(
                items
                    .into_iter()
                    .map(|item| normalize_path(&root.join(item)))
                    .collect(),
            )
        }),
        None => Some(None),
    }
}

fn supports_single_target_root(source: &str) -> bool {
    let Some(version) = tools_version_directive(source) else {
        return false;
    };
    let mut parts = version.split('.');
    let major = parts.next().and_then(|part| part.parse::<u32>().ok());
    let minor = parts.next().and_then(|part| part.parse::<u32>().ok());
    major.zip(minor).is_some_and(|version| version >= (5, 9))
}

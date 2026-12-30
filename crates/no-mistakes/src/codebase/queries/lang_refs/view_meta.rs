use super::view::Facts;
use std::path::Path;

pub(super) fn declarations<'a>(
    facts: &'a Facts,
    path: &Path,
) -> Option<impl Iterator<Item = (&'a String, u32, &'static str)>> {
    let (decls, lines, kinds) = match facts {
        Facts::Lang(facts, project, _) => {
            let file = project(facts).files.get(path)?;
            (
                &file.declarations,
                &file.declaration_lines,
                &file.declaration_kinds,
            )
        }
        Facts::Swift(facts) => {
            let file = facts.files.get(path)?;
            (
                &file.declarations,
                &file.declaration_lines,
                &file.declaration_kinds,
            )
        }
        Facts::Dotnet(facts) => {
            let file = facts.files.get(path)?;
            (
                &file.declarations,
                &file.declaration_lines,
                &file.declaration_kinds,
            )
        }
    };
    Some(
        decls
            .iter()
            .zip(lines)
            .enumerate()
            .map(|(i, (name, line))| (name, *line, kinds.get(i).copied().unwrap_or("declaration"))),
    )
}

pub(super) fn is_test_file(facts: &Facts, root: &Path, path: &Path, runnable_only: bool) -> bool {
    match facts {
        Facts::Swift(facts) => {
            let Some(file) = facts.files.get(path) else {
                return false;
            };
            if runnable_only && file.is_support {
                return false;
            }
            file.target.as_ref().is_some_and(|target| {
                facts
                    .packages
                    .iter()
                    .any(|pkg| pkg.targets.get(target).is_some_and(|meta| meta.is_test))
            })
        }
        Facts::Dotnet(facts) => {
            let Some(file) = facts.files.get(path) else {
                return false;
            };
            if runnable_only && file.is_support {
                return false;
            }
            file.has_test_methods
                || file
                    .project
                    .as_ref()
                    .is_some_and(|proj| facts.projects.get(proj).is_some_and(|meta| meta.is_test))
        }
        Facts::Lang(_, _, _) => is_rust_test_path(root, path),
    }
}

fn is_rust_test_path(root: &Path, path: &Path) -> bool {
    let rel = path.strip_prefix(root).unwrap_or(path);
    let name = rel.file_name().and_then(|n| n.to_str()).unwrap_or("");
    if name == "tests.rs" || name.ends_with("_test.rs") || name.ends_with("_tests.rs") {
        return true;
    }
    rel.components()
        .any(|comp| comp.as_os_str().to_str() == Some("tests"))
}

pub(super) fn rust_re_exports_of(
    facts: &Facts,
    re_export_file: &Path,
    source_file: &Path,
    original_name: &str,
) -> Vec<(String, u32)> {
    let Facts::Lang(collected, project, _) = facts else {
        return Vec::new();
    };
    let lang_facts = project(collected);
    let (Some(file), Some(source)) = (
        lang_facts.files.get(re_export_file),
        lang_facts.files.get(source_file),
    ) else {
        return Vec::new();
    };
    let mut matches: Vec<(String, u32)> = file
        .re_exports
        .iter()
        .filter(|item| {
            if item.original != original_name {
                return false;
            }
            if re_export_file == source_file {
                // Resolution excludes the declaring file from source_paths.
                return !item.absolute
                    && item.scope.is_empty()
                    && (item.segments.len() == 1
                        || matches!(item.segments.as_slice(), [prefix, _] if prefix == "self"));
            }
            item.source_paths.contains(&source.path)
                || (!item.resolved
                    && !item.absolute
                    && re_export_source_matches(item.source_module.as_deref(), source, lang_facts))
        })
        .map(|item| (item.exported.clone(), item.line))
        .collect();
    matches.sort();
    matches.dedup();
    matches
}

fn re_export_source_matches(
    re_export_source: Option<&str>,
    source: &crate::codebase::lang_frontends::LangFileFacts,
    facts: &crate::codebase::lang_frontends::LangFactMap,
) -> bool {
    match (re_export_source, source.module.as_deref()) {
        (Some(re_mod), Some(src_mod)) => {
            re_mod == src_mod || re_mod.starts_with(&format!("{src_mod}."))
        }
        (None, None) => true,
        (Some(re_mod), None) => !facts.files_by_module.contains_key(re_mod),
        (None, Some(_)) => false,
    }
}

pub(super) fn capture_line(facts: &Facts, path: &Path, target: &Path, name: &str) -> Option<u32> {
    let Facts::Lang(collected, project, _) = facts else {
        return None;
    };
    let map = project(collected);
    if let Some(lines) = map.reference_lines.get(path) {
        return lines.get(target)?.get(name).copied();
    }
    map.files.get(path)?.capture_lines.get(name).copied()
}

impl super::view::View {
    pub(super) fn declaration_info_in(
        &self,
        path: &Path,
        name: &str,
    ) -> Option<(u32, &'static str)> {
        declarations(&self.facts, path)?
            .filter(|(n, _, _)| *n == name)
            .map(|(_, line, kind)| (line, kind))
            .min()
    }

    pub(crate) fn is_test_file(&self, path: &Path, runnable_only: bool) -> bool {
        is_test_file(&self.facts, &self.root, path, runnable_only)
    }
}

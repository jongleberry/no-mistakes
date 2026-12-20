use super::view::Facts;
use std::path::Path;

pub(super) fn declaration_info_in(
    facts: &Facts,
    path: &Path,
    name: &str,
) -> Option<(u32, &'static str)> {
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
    let index = decls
        .binary_search_by(|item| item.as_str().cmp(name))
        .ok()?;
    let line = lines.get(index).copied()?;
    let kind = kinds.get(index).copied().unwrap_or("declaration");
    Some((line, kind))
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

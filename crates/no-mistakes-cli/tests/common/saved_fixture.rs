use std::path::{Path, PathBuf};

pub fn materialize(category: &str, name: &str) -> tempfile::TempDir {
    let source = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures")
        .join(category)
        .join(name);
    materialize_path(&source)
}

pub fn materialize_path(source: &Path) -> tempfile::TempDir {
    let destination = tempfile::TempDir::new().expect("create fixture destination");
    copy_tree(source, destination.path());
    destination
}

fn copy_tree(source: &Path, destination: &Path) {
    for entry in ignore::WalkBuilder::new(source)
        .hidden(false)
        .ignore(false)
        .git_ignore(false)
        .git_global(false)
        .git_exclude(false)
        .require_git(false)
        .parents(false)
        .build()
        .map(Result::unwrap)
        .filter(|entry| entry.path() != source)
    {
        let relative = entry.path().strip_prefix(source).unwrap();
        let target = destination.join(relative);
        let file_type = entry.file_type();
        if file_type.is_some_and(|file_type| file_type.is_symlink()) {
            std::fs::create_dir_all(target.parent().unwrap()).unwrap();
            #[cfg(unix)]
            std::os::unix::fs::symlink(std::fs::read_link(entry.path()).unwrap(), target).unwrap();
        } else if file_type.is_some_and(|file_type| file_type.is_dir()) {
            std::fs::create_dir_all(&target).unwrap();
        } else {
            copy_file(source, destination, relative);
        }
    }
}

pub fn copy_file(source: &Path, destination: &Path, relative: &Path) {
    assert!(relative
        .components()
        .all(|part| matches!(part, std::path::Component::Normal(_))));
    let target = destination.join(relative);
    std::fs::create_dir_all(target.parent().unwrap()).unwrap();
    let bytes = std::fs::read(source.join(relative)).unwrap();
    let encoded = std::str::from_utf8(&bytes).ok().filter(|text| {
        text.contains("{{FIXTURE_ROOT}}")
            || text.contains("{{FORM_FEED}}")
            || text.contains("{{VERTICAL_TAB}}")
    });
    if let Some(text) = encoded {
        // The materialized root and control bytes cannot be stored in
        // the committed fixture.
        let materialized = text
            .replace("{{FIXTURE_ROOT}}", &destination.display().to_string())
            .replace("{{FORM_FEED}}", "\u{000c}")
            .replace("{{VERTICAL_TAB}}", "\u{000b}");
        std::fs::write(target, materialized).unwrap();
    } else {
        std::fs::copy(source.join(relative), target).unwrap();
    }
}

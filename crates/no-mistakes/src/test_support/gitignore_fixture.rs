use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, SystemTime};
use tempfile::TempDir;

pub fn materialize_gitignore_fixture(name: &str) -> TempDir {
    let source = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/gitignore")
        .join(name);
    let destination = materialize_saved_fixture(&source);
    let gitignore_fixture = destination.path().join(".gitignore.fixture");
    if gitignore_fixture.exists() {
        std::fs::rename(gitignore_fixture, destination.path().join(".gitignore")).unwrap();
    }
    destination
}

/// `std::fs::copy` keeps the source's modification time on macOS, so a test that
/// later copies a same-size file over a committed one can leave git seeing no
/// change. A distinct past time per copied file makes every such copy visible.
fn give_distinct_modified_time(path: &Path) {
    static NEXT_SECOND: AtomicU64 = AtomicU64::new(1_000_000_000);
    let second = NEXT_SECOND.fetch_add(1, Ordering::Relaxed);
    std::fs::File::options()
        .write(true)
        .open(path)
        .unwrap()
        .set_modified(SystemTime::UNIX_EPOCH + Duration::from_secs(second))
        .unwrap();
}

/// Copies a saved fixture to a per-test root so parser instrumentation from
/// parallel tests cannot observe the same absolute source paths.
pub fn materialize_saved_fixture(source: &Path) -> TempDir {
    materialize_saved_fixture_into(source, TempDir::new().expect("create fixture destination"))
}

pub fn materialize_saved_fixture_into(source: &Path, destination: TempDir) -> TempDir {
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
        let mut target = destination.path().join(relative);
        if entry
            .file_type()
            .is_some_and(|file_type| file_type.is_dir())
        {
            std::fs::create_dir_all(&target).unwrap();
        } else {
            // Keep dependency manifests invisible to GitHub until the test owns the copy.
            if target
                .extension()
                .is_some_and(|ext| ext == "manifest-fixture")
            {
                target.set_extension("");
            }
            std::fs::create_dir_all(target.parent().unwrap()).unwrap();
            std::fs::copy(entry.path(), &target).unwrap();
            give_distinct_modified_time(&target);
        }
    }
    destination
}

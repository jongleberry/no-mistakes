use no_mistakes_invocation::platform::path::is_windows_host;
use no_mistakes_invocation::RepoPath;
use std::path::Path;

// A separator in the original literal prefix is a directory boundary.
// `../linked/` matches files inside `linked` and not `linked-old`.
// A prefix that stops mid-component, such as `../linked/Suite`, still matches
// the remainder of that component (`SuiteTests.cs`).
pub(super) fn matches(file: &Path, base: &Path, directory_boundary: bool) -> bool {
    components_match(file, base, directory_boundary, is_windows_host())
}

pub(super) fn ends_with_separator(prefix: &str) -> bool {
    prefix.ends_with('/') || prefix.ends_with('\\')
}

fn components_match(file: &Path, base: &Path, directory_boundary: bool, ignore_case: bool) -> bool {
    let file = RepoPath::slash_os_display(file);
    let base = RepoPath::slash_os_display(base);
    let (file, base) = if ignore_case {
        (file.to_lowercase(), base.to_lowercase())
    } else {
        (file, base)
    };
    let file_parts: Vec<&str> = file.split('/').filter(|part| !part.is_empty()).collect();
    let base_parts: Vec<&str> = base.split('/').filter(|part| !part.is_empty()).collect();
    if base_parts.is_empty() || file_parts.len() < base_parts.len() {
        return false;
    }
    let complete = if directory_boundary {
        base_parts.len()
    } else {
        base_parts.len() - 1
    };
    if file_parts[..complete] != base_parts[..complete] {
        return false;
    }
    if directory_boundary {
        return file_parts.len() > base_parts.len();
    }
    file_parts[complete].starts_with(base_parts[complete])
}

#[cfg(all(test, any(nm_shard_all, nm_shard_2)))]
mod tests {
    use super::*;

    #[test]
    fn directory_boundary_rejects_sibling_prefix() {
        let inside = Path::new("/repo/linked/InsideTests.cs");
        let sibling = Path::new("/repo/linked-old/OtherTests.cs");
        let linked = Path::new("/repo/linked");
        assert!(components_match(inside, linked, true, false));
        assert!(!components_match(sibling, linked, true, false));
        assert!(components_match(
            Path::new("/repo/linked/SuiteTests.cs"),
            Path::new("/repo/linked/Suite"),
            false,
            false
        ));
        assert!(!components_match(
            inside,
            Path::new("/repo/linked/Suite"),
            false,
            false
        ));
    }

    #[test]
    fn partial_component_matching_follows_requested_case() {
        let base = Path::new("/repo/project/Specs");
        let file = Path::new("/repo/project/specs/UnitTests.cs");
        assert!(!components_match(file, base, false, false));
        assert!(components_match(file, base, false, true));
        assert_eq!(matches(file, base, false), is_windows_host());
    }

    #[test]
    fn separator_detection_accepts_both_slashes() {
        assert!(ends_with_separator("../linked/"));
        assert!(ends_with_separator("..\\linked\\"));
        assert!(!ends_with_separator("../linked/Suite"));
        assert!(!components_match(
            Path::new("/repo/file.cs"),
            Path::new("/"),
            true,
            false
        ));
    }
}

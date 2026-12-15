//! Module anchors omit the directory text. A glob interprets it only in the pattern.
use super::{PathAnchor, PathOrigin, ResolvedCallSite, TsFileFacts};
use std::path::Path;

pub(in super::super) const GLOB_FIX: &str = r#"pass the fixture directory as a literal `cwd` with a relative pattern, for example `globSync("*.json", { cwd: join(__dirname, "fixtures") })`"#;

pub(in super::super) fn module_pattern(
    atom: &PathOrigin,
    file: &Path,
    node: bool,
    root: &Path,
) -> Option<String> {
    if atom.glob_cwd_len.is_some() {
        return None;
    }
    let parents = if atom.anchor == PathAnchor::Module {
        atom.segments
            .iter()
            .take_while(|part| *part == "..")
            .count()
    } else {
        atom.module_glob_parents?
    };
    let dir = file
        .parent()?
        .ancestors()
        .nth(parents)?
        .strip_prefix(root)
        .ok()?;
    dir.iter().find_map(|part| {
        let text = no_mistakes_invocation::RepoPath::slash_portable_cow(Path::new(part));
        let simple = if node {
            PathOrigin::is_simple_node_glob(&text)
        } else {
            PathOrigin::is_simple_glob(&text)
        };
        (!simple || text.contains(['*', '?'])).then(|| text.into_owned())
    })
}

pub(in super::super) fn scan_directory(
    origin: Option<&PathOrigin>,
    site: &ResolvedCallSite,
    root: &Path,
) -> Option<String> {
    use super::super::enumerators;
    if !enumerators::is_glob(site) || enumerators::is_import_meta_glob(site) {
        return None;
    }
    let node = enumerators::uses_node_glob_syntax(site);
    origin?
        .atoms()
        .iter()
        .find_map(|atom| module_pattern(atom, &site.file, node, root))
}

pub(in super::super) fn unsafe_glob_pattern(
    origin: Option<&PathOrigin>,
    site: &ResolvedCallSite,
    root: &Path,
) -> bool {
    super::super::enumerators::is_glob(site)
        && origin.is_some_and(|origin| {
            let node_glob = super::super::enumerators::uses_node_glob_syntax(site);
            origin.atoms().iter().any(|atom| {
                if !super::super::enumerators::is_import_meta_glob(site)
                    && module_pattern(atom, &site.file, node_glob, root).is_some()
                {
                    return true;
                }
                if node_glob {
                    atom.unsafe_node_glob_segments
                } else {
                    atom.unsafe_glob_segments
                }
            })
        })
}

pub(in super::super) fn ownership_glob_safe(
    origin: Option<&PathOrigin>,
    site: &ResolvedCallSite,
    root: &Path,
    facts: Option<&TsFileFacts>,
) -> bool {
    !unsafe_glob_pattern(origin, site, root)
        || facts
            .and_then(super::super::owned::path_provenance)
            .is_some_and(|provenance| {
                let forwarded_parameter = provenance.arg_paths.get(&site.offset).is_some_and(|paths| {
                    paths.iter().any(|(index, origin)| {
                        *index == 0
                            && origin
                                .atoms()
                                .iter()
                                .any(|atom| atom.param.is_some())
                    })
                });
                forwarded_parameter
                    && provenance
                        .literal_path_args
                        .contains(&(site.offset, 0, None))
            })
}

pub(in super::super) struct GlobWrite {
    pub file: std::path::PathBuf,
    pub line: u32,
    pub directory: Option<String>,
}

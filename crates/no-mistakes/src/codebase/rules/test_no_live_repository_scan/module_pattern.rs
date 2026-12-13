//! Module anchors omit the directory text. A glob interprets it only in the pattern.
use super::{PathAnchor, PathOrigin, ResolvedCallSite};
use std::path::Path;

pub(in super::super) fn module_pattern(atom: &PathOrigin, file: &Path, node: bool) -> bool {
    atom.anchor == PathAnchor::Module
        && atom.glob_cwd_len.is_none()
        && file
            .parent()
            .and_then(|dir| {
                dir.ancestors().nth(
                    atom.segments
                        .iter()
                        .take_while(|part| *part == "..")
                        .count(),
                )
            })
            .is_some_and(|dir| {
                dir.iter().any(|part| {
                    let text =
                        no_mistakes_invocation::RepoPath::slash_portable_cow(Path::new(part));
                    text.contains(['*', '?'])
                        || if node {
                            !PathOrigin::is_simple_node_glob(&text)
                        } else {
                            !PathOrigin::is_simple_glob(&text)
                        }
                })
            })
}

pub(in super::super) fn unsafe_glob_pattern(
    origin: Option<&PathOrigin>,
    site: &ResolvedCallSite,
) -> bool {
    super::super::enumerators::is_glob(site)
        && origin.is_some_and(|origin| {
            let node_glob = super::super::enumerators::uses_node_glob_syntax(site);
            origin.atoms().iter().any(|atom| {
                if !super::super::enumerators::is_import_meta_glob(site)
                    && module_pattern(atom, &site.file, node_glob)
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

use super::compile_patterns;
use roxmltree::{Document, Node};
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

fn attribute<'a>(item: Node<'a, '_>, name: &str) -> Option<&'a str> {
    item.attributes()
        .find(|attr| attr.name().eq_ignore_ascii_case(name))
        .map(|attr| attr.value())
}

pub(super) fn apply(
    xml: &str,
    directory: &Path,
    inventory: &[PathBuf],
    files: &mut BTreeSet<PathBuf>,
) {
    let local = || super::default_compile_files(inventory, directory);
    let Ok(document) = Document::parse(xml) else {
        files.extend(local());
        return;
    };
    // Directory.Build files are implicit imports. Their contents are not
    // evaluated here. Use only the request's visible inventory.
    let inherited = |name: &str| {
        inventory.iter().any(|file| {
            file.file_name().is_some_and(|part| part == name)
                && file
                    .parent()
                    .is_some_and(|parent| directory.starts_with(parent))
        })
    };
    if inherited("Directory.Build.props") {
        files.extend(local());
    }
    for item in document.descendants().filter(Node::is_element) {
        let name = item.tag_name().name();
        // Only the static path lacks imported items. Keep local candidates
        // at the import position so later unconditional removals still win.
        if name.eq_ignore_ascii_case("Import") {
            files.extend(local());
            continue;
        }
        if !name.eq_ignore_ascii_case("Compile")
            || !item
                .parent_element()
                .is_some_and(|parent| parent.tag_name().name().eq_ignore_ascii_case("ItemGroup"))
        {
            continue;
        }
        // XML decoding must precede MSBuild list splitting. For example,
        // the semicolon in R&amp;D belongs to a single path component.
        let paths = |name| {
            attribute(item, name)
                .into_iter()
                .flat_map(|list| list.split(';'))
                .map(str::trim)
                .filter(|value| !value.is_empty())
                .flat_map(|value| compile_patterns::expand(directory, value, inventory))
        };
        // Exclusions affect only this Include, never earlier additions.
        let excluded: BTreeSet<_> = paths("Exclude").collect();
        if attribute(item, "Include")
            .is_some_and(|value| ["$(", "@(", "%("].iter().any(|token| value.contains(token)))
        {
            files.extend(local().into_iter().filter(|file| !excluded.contains(file)));
        }
        files.extend(paths("Include").filter(|file| !excluded.contains(file)));
        // Unknown build conditions cannot prove that a file was removed.
        if !item
            .ancestors()
            .any(|node| attribute(node, "Condition").is_some())
        {
            for path in paths("Remove") {
                files.remove(&path);
            }
        }
    }
    if inherited("Directory.Build.targets") {
        files.extend(local());
    }
}

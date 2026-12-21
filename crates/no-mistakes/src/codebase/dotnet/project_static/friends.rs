use roxmltree::Document;
use std::collections::BTreeSet;

/// Friend assemblies from `<InternalsVisibleTo Include="…" />` items, read from the parsed XML so
/// comments, attribute spacing and quoting follow XML rules.
pub(super) fn static_friends(xml: &str) -> BTreeSet<String> {
    let Ok(doc) = Document::parse(xml) else {
        return BTreeSet::new();
    };
    doc.descendants()
        .filter(|n| {
            n.is_element()
                && n.tag_name()
                    .name()
                    .eq_ignore_ascii_case("InternalsVisibleTo")
        })
        .filter_map(|item| {
            item.attributes()
                .find(|attr| attr.name().eq_ignore_ascii_case("Include"))
        })
        .map(|attr| attr.value().trim())
        .filter(|name| !name.is_empty())
        .map(str::to_owned)
        .collect()
}

#[cfg(all(test, any(nm_shard_all, nm_shard_2)))]
#[path = "friends_tests.rs"]
mod tests;

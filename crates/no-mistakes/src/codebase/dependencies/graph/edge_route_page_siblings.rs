// Without a route-consistency frontendRoot, only project pages that compete
// with a server route with an affix or converter. Other pages stay out of scope.
fn add_page_siblings(
    defs: &mut Vec<RouteDef>,
    apps: &[crate::server_routes::next_metadata::MetadataApp],
    files: &[PathBuf],
    facts: Option<&dyn TsFactLookup>,
) {
    use crate::codebase::ts_routes::matcher::{
        has_affix_or_converter, is_dynamic_definition_segment, match_certainty, MatchCertainty,
    };

    let probes: rustc_hash::FxHashSet<String> = defs
        .iter()
        .filter(|def| !def.is_page)
        .filter(|def| def.pattern.split('/').any(has_affix_or_converter))
        .map(|def| {
            def.pattern
                .split('/')
                .map(|seg| {
                    if is_dynamic_definition_segment(seg) {
                        "*"
                    } else {
                        seg
                    }
                })
                .collect::<Vec<_>>()
                .join("/")
        })
        .collect();
    if probes.is_empty() {
        return;
    }
    for (file, pattern) in
        crate::server_routes::next_metadata::collect_metadata_app_pages(apps, files, &|config| {
            let file = facts?.get_ts_facts(config)?;
            file.parse_error.is_none().then(|| file.next_mount.clone())
        })
    {
        if probes
            .iter()
            .any(|probe| match_certainty(probe, &pattern) == Some(MatchCertainty::Certain))
        {
            defs.push(RouteDef::page(file, pattern));
        }
    }
}

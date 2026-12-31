use super::Load;
use crate::codebase::lang_frontends::LangFactMap;
use crate::codebase::lang_frontends::{
    http_evidence::route_pairs_from_facts, http_routes::join_route, NativeRouteFact,
};

pub(in crate::codebase::lang_frontends::php) fn link(
    facts: &mut LangFactMap,
    loads: Vec<Vec<Load>>,
) {
    let loads: Vec<_> = loads.into_iter().flatten().collect();
    let mut gaps = std::collections::BTreeMap::new();
    let mut diagnosed = std::collections::BTreeSet::new();
    for file in facts.files.values_mut().filter(|f| !f.routes.is_empty()) {
        let mut prefixes = std::collections::BTreeSet::new();
        for load in loads
            .iter()
            .filter(|load| file.path.starts_with(&load.directory))
        {
            if load.prefix.is_none() {
                let key = (load.file.clone(), load.line);
                if load.emit_diagnostic {
                    diagnosed.insert(key.clone());
                }
                gaps.entry(key)
                    .or_insert_with(std::collections::BTreeSet::new)
                    .extend(
                        file.routes
                            .iter()
                            .map(|route| (file.path.clone(), route.clone())),
                    );
            }
            if load.excluded {
                prefixes.insert("");
                if load.prefix.is_some() {
                    file.route_diagnostics.push((
                        file.routes[0].line,
                        "Symfony route loader prefix may be missing because of exclusions. Keeping both local and prefixed paths."
                            .into(),
                    ));
                }
            }
            prefixes.insert(load.prefix.as_deref().unwrap_or(""));
        }
        if !prefixes.is_empty() {
            let routes = std::mem::take(&mut file.routes);
            for prefix in prefixes {
                for route in &routes {
                    file.routes.push(NativeRouteFact {
                        path: join_route(Some(prefix), &route.path),
                        ..route.clone()
                    });
                }
            }
        }
        file.route_diagnostics.sort();
        file.route_diagnostics.dedup();
        file.routes.sort();
        file.routes.dedup();
        file.route_handlers = route_pairs_from_facts(&file.routes);
    }
    for ((file, line), handlers) in gaps {
        let Some(owner) = facts.files.get_mut(&file) else {
            continue;
        };
        if diagnosed.contains(&(file, line)) {
            owner.route_diagnostics.push((
                line,
                "Symfony route loader prefix may be missing. Use a literal directory and prefix."
                    .into(),
            ));
            owner.route_diagnostics.sort();
            owner.route_diagnostics.dedup();
        }
        owner
            .mount_handlers
            .entry(line)
            .or_default()
            .extend(handlers);
    }
}

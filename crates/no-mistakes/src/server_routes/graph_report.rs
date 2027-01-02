#[path = "autoload.rs"]
mod autoload;
#[path = "iterations.rs"]
mod iterations;

fn build_report_with_session(
    prepared: &PreparedServerAnalysis,
    facts: &mut FileFactsMap,
    native_calls: &HashMap<PathBuf, Vec<crate::codebase::lang_frontends::NativeHttpCallFact>>,
    client_paths: &[ClientSource],
) -> ProjectReport {
    iterations::standalone(facts, prepared);
    let visible = facts.keys().cloned().collect::<crate::fx::PathSet>();
    let resolver = ImportResolver::new_in_session(&prepared.tsconfig, Some(&visible), &prepared.session);
    build_report_and_relationships(
        &prepared.root,
        facts,
        native_calls,
        Some(autoload::Modules { session: &prepared.session, paths: &prepared.source_files, lookup: &prepared.facts }),
        Some(ClientRelationshipInputs { analysis: prepared, source_paths: client_paths }),
        &resolver,
    ).0
}

pub(super) fn build_report_with_resolver(
    root: &Path,
    facts: &mut FileFactsMap,
    modules: Option<autoload::Modules<'_>>,
    resolver: &dyn ImportResolution,
) -> ProjectReport {
    let empty = HashMap::new();
    build_report_and_relationships(root, facts, &empty, modules, None, resolver).0
}

pub(super) fn build_prepared_report(
    prepared: &PreparedServerAnalysis,
    facts: &mut FileFactsMap,
    native_calls: &HashMap<PathBuf, Vec<crate::codebase::lang_frontends::NativeHttpCallFact>>,
    client_paths: &[ClientSource],
) -> PreparedProjectReport {
    iterations::standalone(facts, prepared);
    let visible = facts.keys().cloned().collect::<crate::fx::PathSet>();
    let resolver = ImportResolver::new_in_session(&prepared.tsconfig, Some(&visible), &prepared.session);
    let (report, relationships) = build_report_and_relationships(
        &prepared.root,
        facts,
        native_calls,
        Some(autoload::Modules { session: &prepared.session, paths: &prepared.source_files, lookup: &prepared.facts }),
        Some(ClientRelationshipInputs { analysis: prepared, source_paths: client_paths }),
        &resolver,
    );
    PreparedProjectReport {
        report,
        relationships: PreparedRelationshipIndex::from_edges(
            relationships
                .into_iter()
                .map(|edge| CanonicalEdge::new(edge.from, edge.to, edge.kind)),
            |node| public_node(&prepared.root, node),
        ),
    }
}

fn build_report_and_relationships(
    root: &Path,
    facts: &mut FileFactsMap,
    native_calls: &HashMap<PathBuf, Vec<crate::codebase::lang_frontends::NativeHttpCallFact>>,
    modules: Option<autoload::Modules<'_>>,
    client_inputs: Option<ClientRelationshipInputs<'_>>,
    resolver: &dyn ImportResolution,
) -> (ProjectReport, Vec<RelationshipEdge>) {
    let mut routes = Vec::new();
    let mut relationships = Vec::new();
    let mut diagnostics = Vec::new();
    let plugins = callbacks::resolve(facts, resolver, |source, plugin| {
        diagnostics.push(plugin_exports::unresolved(root, modules.as_ref(), resolver, source, plugin));
    });
    let mut imports = super::hono_imports::ImportIndex::default();
    let mut mounts = resolve_mounts_with_resolver(facts, &mut imports, resolver, |path, line, message| {
        diagnostics.push(Diagnostic {
            severity: Severity::Warning,
            affected_files: Default::default(),
            file: relative_string(root, path),
            line,
            message: message.into(),
        });
    });
    let start = mounts.len();
    let first = diagnostics.len();
    let mut seeds = autoload::resolve(root, facts, modules, resolver, &mut mounts, &mut diagnostics);
    seeds.extend(plugins::mount(root, facts, plugins, &mut mounts, &mut diagnostics));
    propagation::apply(root, &mounts[start..], &mut diagnostics[first..], seeds);
    for (path, file_facts) in facts.iter() {
        diagnostics.extend(
            file_facts
                .diagnostics
                .iter()
                .map(|(line, message)| Diagnostic {
                    severity: Severity::Warning,
                    affected_files: callbacks::affected_files(root, path, message),
                    file: relative_string(root, path),
                    line: *line,
                    message: message.clone(),
                }),
        );
        let imported = super::hono_imports::imported_routes(
            root, path, file_facts, facts, &mut imports, resolver, &mut diagnostics,
        );
        let express = super::mounts::express::routes(
            root, path, file_facts, facts, &mut imports, resolver, &mut diagnostics,
        );
        for site in file_facts.routes.iter().chain(&imported).chain(&express) {
            for route in expand_site(root, site, facts, &mounts) {
                let relationship = RelationshipEdge {
                    from: RelationshipNode::File(crate::config::resolve(
                        root,
                        Path::new(&route.file),
                    )),
                    to: RelationshipNode::Route(route.route.clone()),
                    kind: EdgeKind::ServerRoute,
                };
                relationships.push(relationship);
                routes.push(route);
            }
        }
    }
    routes.sort();
    routes.dedup_by(|route, retained| retained.merge_matching_paths(route));
    let (mut calls, mut uncertain_edges) = (std::collections::BTreeMap::new(), std::collections::BTreeMap::new());
    if let Some(inputs) = client_inputs {
        configured_clients(&inputs, &routes, &mut diagnostics, &mut relationships, &mut calls, &mut uncertain_edges);
        relationships.extend(client_call_relationships(inputs, &routes, &mut diagnostics, &mut uncertain_edges));
    }
    relationships.extend(stored_client_call_relationships(facts, native_calls, &routes));
    relationships.sort();
    relationships.dedup();
    let mut edges = relationships
        .iter()
        .map(|relationship| Edge {
            from: public_node(root, &relationship.from),
            to: public_node(root, &relationship.to),
            calls: calls.remove(relationship).unwrap_or_default(),
            uncertain: uncertain_edges.get(relationship).copied().unwrap_or(false),
            kind: relationship.kind,
        })
        .collect::<Vec<_>>();
    edges.sort();
    edges.dedup();
    diagnostics.sort();
    diagnostics.dedup();
    let dynamic_routes = routes
        .iter()
        .filter(|route| route.route.contains('*') || route.has_affixed_parameter(&route.route))
        .count();
    (ProjectReport {
        summary: Summary {
            total_routes: routes.len(),
            total_files: facts.values().filter(|file| !file.evidence_only).count(),
            dynamic_routes,
        },
        routes,
        edges,
        diagnostics,
    }, relationships)
}
include!("graph_client_calls.rs");
include!("graph_stored_client_calls.rs");
include!("configured_clients.rs");

fn expand_site(
    root: &Path,
    site: &RouteSite,
    facts: &FileFactsMap,
    mounts: &[crate::server_routes::mounts::ResolvedMount],
) -> Vec<ServerRoute> {
    prefixes_for(site, facts, mounts)
        .into_iter()
        .map(|prefix| {
            let mut paths = prefix.append(&site.raw_path);
            if (site.framework == crate::server_routes::types::Framework::Heuristic
                && site.path.contains("<uuid-ci:"))
                || (site.framework == crate::server_routes::types::Framework::TanstackStart
                    && site.path != site.raw_path)
            {
                let match_paths = prefix.append(&site.path);
                paths.matching = Some(match_paths.matching.unwrap_or(match_paths.reported));
            }
            ServerRoute {
                file: relative_string(root, &site.file),
                line: site.line,
                method: site.method.clone(),
                route: normalize_route(&paths.reported),
                raw_path: paths.reported,
                query_params: site.query_params.clone(),
                framework: site.framework,
                matching_paths: paths.matching.into_iter().collect(),
                implicit_head: site.implicit_head,
            }
        })
        .collect()
}

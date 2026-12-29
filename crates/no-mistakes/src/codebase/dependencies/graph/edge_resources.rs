/// Produce canonical consumer → resource edges using only the prepared visible
/// inventory. The inventory is never walked from a call site: directory and
/// glob expansions are memoized for this build and repeated calls reuse them.
fn collect_timed_resource_edges(
    root: &Path,
    files: &[PathBuf],
    facts: &dyn TsFactLookup,
    resource_candidates: &[PathBuf],
    interner: &PathInterner,
    trace_initialization: bool,
    resolvers: ResourceResolvers<'_>,
) -> ResourceEdgeBatch {
    // Parsing already happened when collecting TS facts.  Each consumer can be
    // filtered independently, so keep this collection parallel and sort below
    // before constructing the canonical graph output.
    let (mut calls, mut diagnostics): (Vec<_>, Vec<_>) = files
        .par_iter()
        .map(|consumer| {
            let Some(file_facts) = facts.get_ts_facts(consumer) else {
                return (Vec::new(), Vec::new());
            };
            if file_facts.resource_calls.is_empty() && file_facts.resource_diagnostics.is_empty() {
                return (Vec::new(), Vec::new());
            }
            // Start from exported scopes. When any reached scope makes an
            // unresolved call, keep the file-wide fallback so sibling classes
            // constructed through that call are never omitted.
            let exported = import_scopes(file_facts, ImportRoots::Exported);
            // Module-level callbacks, such as test bodies, add only the scopes
            // they reach: nearly all of them make an unresolved call, such as
            // `expect(x).toBe(y)`, so the fallback would count uncalled reads.
            let callbacks = std::cell::OnceCell::new();
            let in_callback = |scope: Option<_>| {
                scope.is_some_and(|id| {
                    callbacks
                        .get_or_init(|| import_scopes(file_facts, ImportRoots::Resource))
                        .contains(&id)
                })
            };
            let diagnostics = file_facts
                .resource_diagnostics
                .iter()
                .filter_map(|diagnostic| {
                    let module_closure =
                        !resource_diagnostic_is_reachable(diagnostic, file_facts, &exported);
                    if module_closure && !in_callback(diagnostic.function_scope_id) {
                        return None;
                    }
                    Some(ResourceGraphDiagnostic {
                        consumer: consumer.clone(),
                        kind: diagnostic.kind,
                        line: diagnostic.line,
                        module_closure,
                    })
                })
                .collect();
            let evaluation = std::cell::OnceCell::new();
            let calls = file_facts
                .resource_calls
                .iter()
                .map(|call| {
                    let proven = names_module_url(call)
                        || resource_is_reachable(call, file_facts, &exported);
                    (call, !proven)
                })
                .filter(|(call, module_closure)| {
                    !module_closure || in_callback(call.function_scope_id)
                })
                .map(|(call, module_closure)| ResolvedResourceCall {
                    consumer: consumer.clone(),
                    eager: trace_initialization
                        && call.function_scope_id.is_none_or(|id| {
                            evaluation
                                .get_or_init(|| import_scopes(file_facts, ImportRoots::Evaluation))
                                .contains(&id)
                        }),
                    module_closure,
                    key: resource_resolution_key(root, consumer, call, resolvers.module_urls),
                    site: ResourceCallSite {
                        call_kind: match call.kind {
                            ResourceCallKind::HtmlBundle => "html-module-script",
                            ResourceCallKind::ReadFile => "read-file",
                            ResourceCallKind::ReadFileSync => "read-file-sync",
                            ResourceCallKind::ReadDirectory => "read-directory",
                            ResourceCallKind::ReadDirectorySync => "read-directory-sync",
                            ResourceCallKind::Glob => "glob",
                            ResourceCallKind::GlobSync => "glob-sync",
                            ResourceCallKind::ModuleUrl => "module-url",
                            ResourceCallKind::WorkerUrl => "worker-url",
                        }
                        .to_string(),
                        line: call.line,
                    },
                })
                .collect();
            (calls, diagnostics)
        })
        .reduce(
            || (Vec::new(), Vec::new()),
            |(mut calls, mut diagnostics), (mut next_calls, mut next_diagnostics)| {
                calls.append(&mut next_calls);
                diagnostics.append(&mut next_diagnostics);
                (calls, diagnostics)
            },
        );
    calls.sort_by(|left, right| {
        (&left.consumer, &left.key, &left.site).cmp(&(&right.consumer, &right.key, &right.site))
    });
    calls.dedup_by(|left, right| {
        left.consumer == right.consumer
            && left.key == right.key
            && left.site == right.site
            && left.eager == right.eager
            && left.module_closure == right.module_closure
    });
    diagnostics.sort();
    diagnostics.dedup();
    // Dynamic resource diagnostics do not need the visible resource inventory.
    // Avoid canonicalizing every visible file when there are no literal calls to
    // expand, which is the common case in projects that only use dynamic paths.
    if calls.is_empty() {
        return ((Vec::new(), fx_map(), diagnostics), fx_set());
    }
    let candidates = safe_resource_candidates(root, resource_candidates);

    // Expand each unique static resource once.  This is intentionally derived
    // from the prepared candidate list rather than walking the filesystem from
    // every call site, and independent matcher expansions run in parallel.
    let mut unique_keys = calls
        .iter()
        .map(|call| call.key.clone())
        .collect::<Vec<_>>();
    unique_keys.sort();
    unique_keys.dedup();
    let expansion_cache: HashMap<ResourceResolutionKey, Option<Vec<PathBuf>>> = unique_keys
        .into_par_iter()
        .map(|key| {
            let linked = resolvers.links.and_then(|links| links.resource(&key));
            let targets = match linked.as_ref().unwrap_or(&key) {
                // Never read a page outside the prepared safe inventory.
                ResourceResolutionKey::HtmlBundle(page) => exact_candidate(page, &candidates)
                    .first().and_then(|path| html_scripts::targets(path, &candidates, resolvers.session)),
                // A wildcard can name a link under cwd whose target is outside it.
                ResourceResolutionKey::Glob { cwd, pattern } if resolvers.links.is_some() =>
                    glob_targets(candidates.iter(), cwd, pattern, resolvers.links),
                probe => expand_resource_key(probe, &candidates),
            };
            (key, targets)
        })
        .collect();
    let mut eager = fx_set();
    let mut edges = Vec::new();
    let mut details: ResourceEdgeDetails = fx_map();
    for call in calls {
        let targets = expansion_cache
            .get(&call.key)
            .expect("every collected resource key has a cached expansion");
        // An unreadable page or invalid glob has unknown targets.
        let Some(targets) = targets else {
            diagnostics.push(ResourceGraphDiagnostic {
                consumer: call.consumer,
                kind: match call.key {
                    ResourceResolutionKey::HtmlBundle(_) => ResourceDiagnosticKind::UnreadableHtmlBundle,
                    _ => ResourceDiagnosticKind::UnsupportedPattern,
                },
                line: call.site.line,
                module_closure: call.module_closure,
            });
            continue;
        };
        for target in targets {
            if call.eager {
                eager.insert((
                    FileNode::new(interner.intern_path(&call.consumer)),
                    FileNode::new(interner.intern_path(target)),
                ));
            }
            edges.push((
                NodeId::file_in(interner, call.consumer.as_path()),
                NodeId::file_in(interner, target),
                EdgeKind::Resource,
            ));
            details
                .entry((call.consumer.clone(), target.clone()))
                .or_default()
                .push(call.site.clone());
        }
    }
    diagnostics.sort();
    diagnostics.dedup();
    for sites in details.values_mut() {
        sites.sort();
        sites.dedup();
    }
    edges.sort_by(|left, right| {
        (&left.0, &left.1, left.2.sort_key()).cmp(&(&right.0, &right.1, right.2.sort_key()))
    });
    edges.dedup();
    ((edges, details, diagnostics), eager)
}

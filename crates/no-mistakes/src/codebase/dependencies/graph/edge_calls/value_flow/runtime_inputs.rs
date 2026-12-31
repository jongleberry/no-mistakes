// Resolve each call into a shared helper with just its own argument. Reusing
// the union here would let a dead caller contribute a scan to a live one.
type RuntimeSites<'a> = FxHashMap<(&'a std::path::Path, u32, &'a str), &'a ResolvedCallSite>;

fn independent_inputs(
    candidates: &[&ResolvedCallSite],
    owners: &FxHashSet<&NodeId>,
    sites: &RuntimeSites<'_>,
    incoming: &mut ParameterInputs,
    project: impl Fn(&ResolvedCallSite, &ParameterInputs) -> ResolvedCallSite,
) -> Vec<(NodeId, ResolvedCallSite)> {
    let mut result = Vec::new();
    for &call in candidates {
        let Some(id) = call.caller_id else { continue };
        let key = (call.file.to_path_buf(), id);
        let Some(inputs) = incoming.remove(&key) else {
            continue;
        };
        for input in &inputs {
            let Some(site) = sites.get(&(input.file.as_path(), input.offset, input.callee.as_str())) else {
                continue;
            };
            let caller = super::site_source_node(site);
            if owners.contains(&caller) {
                continue;
            }
            incoming.insert(key.clone(), vec![input.clone()]);
            let projected = project(call, incoming);
            if !projected.targets().is_empty() {
                result.push((caller, projected));
            }
        }
        incoming.insert(key, inputs);
    }
    result
}

// Use one wrapper input at a time so an unrelated test cannot supply the
// import context or the callback of the current root.
fn wrapper_inputs(
    site: &ResolvedCallSite,
    sites: &RuntimeSites<'_>,
    incoming: &mut ParameterInputs,
    mut resolve: impl FnMut(&mut ParameterInputs, Option<&std::path::Path>) -> Vec<ResolvedCallSite>,
) -> Vec<(NodeId, ResolvedCallSite)> {
    let key = site.caller_id.map(|id| (site.file.to_path_buf(), id));
    let inputs = key.as_ref().and_then(|key| incoming.remove(key));
    // A runtime redirect can enter the wrapper without any static caller.
    // Project its own callbacks before restoring caller-specific arguments.
    let source = super::site_source_node(site);
    let mut calls: Vec<_> = resolve(incoming, None)
        .into_iter()
        .map(|call| (source.clone(), call))
        .collect();
    if let (Some(key), Some(inputs)) = (key, inputs) {
        for input in &inputs {
            let Some(source) = sites.get(&(input.file.as_path(), input.offset, input.callee.as_str())) else {
                continue;
            };
            incoming.insert(key.clone(), vec![input.clone()]);
            let caller = super::site_source_node(source);
            for call in resolve(incoming, Some(&input.file)) {
                calls.push((caller.clone(), call));
            }
        }
        incoming.insert(key, inputs);
    }
    calls
}

// Resolve each call into a shared helper with just its own argument. Reusing
// the union here would let a dead caller contribute a scan to a live one.
type RuntimeSites<'a> = FxHashMap<(&'a std::path::PathBuf, u32, &'a String), &'a ResolvedCallSite>;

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
        let key = (call.file.clone(), id);
        let Some(inputs) = incoming.remove(&key) else {
            continue;
        };
        for input in &inputs {
            let Some(site) = sites.get(&(&input.file, input.offset, &input.callee)) else {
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
    let key = site.caller_id.map(|id| (site.file.clone(), id));
    let mut calls = Vec::new();
    if let Some(key) = key {
        if let Some(inputs) = incoming.remove(&key) {
            for input in &inputs {
                let Some(source) = sites.get(&(&input.file, input.offset, &input.callee)) else {
                    continue;
                };
                incoming.insert(key.clone(), vec![input.clone()]);
                let caller = super::site_source_node(source);
                for call in resolve(incoming, Some(&input.file)) {
                    calls.push((caller.clone(), call));
                }
            }
            incoming.insert(key, inputs);
            return calls;
        }
    }
    for call in resolve(incoming, None) {
        calls.push((super::site_source_node(site), call));
    }
    calls
}

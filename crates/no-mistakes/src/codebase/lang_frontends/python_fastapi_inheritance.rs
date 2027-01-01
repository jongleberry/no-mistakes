fn inherit_fastapi_unreadable(
    incoming: &FastApiIncoming,
    unreadable: &mut FastApiUnreadable,
) {
    let mut outgoing: BTreeMap<(PathBuf, String), Vec<(PathBuf, String)>> = BTreeMap::new();
    for (child, edges) in incoming {
        for (parent, _, _, _) in edges {
            if let Some(parent) = parent {
                outgoing
                    .entry(parent.clone())
                    .or_default()
                    .push(child.clone());
            }
        }
    }
    let seeds: Vec<_> = unreadable
        .iter()
        .map(|(node, sites)| (node.clone(), sites.clone()))
        .collect();
    for (root, sites) in seeds {
        let mut seen = BTreeSet::from([root.clone()]);
        let mut stack: Vec<_> = outgoing
            .get(&root)
            .into_iter()
            .flatten()
            .cloned()
            .collect();
        while let Some(node) = stack.pop() {
            if !seen.insert(node.clone()) {
                continue;
            }
            unreadable
                .entry(node.clone())
                .or_default()
                .extend(sites.iter().cloned());
            stack.extend(outgoing.get(&node).into_iter().flatten().cloned());
        }
    }
    for sites in unreadable.values_mut() {
        sites.sort();
        sites.dedup();
    }
}

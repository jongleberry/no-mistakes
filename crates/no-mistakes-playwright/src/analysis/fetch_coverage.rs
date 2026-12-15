use crate::analysis::types::{Edge, FetchIndex, TestRef};
use no_mistakes_ts_analysis::fetch::types::{FetchOccurrence, FetchSide};
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::sync::Arc;

pub type FetchKey = (String, String);
pub type FetchCoverageEntry = BTreeMap<
    FetchKey,
    (
        BTreeSet<Arc<String>>,
        BTreeSet<TestRef>,
        BTreeSet<Arc<String>>,
    ),
>;

pub fn seed_fetch_coverage(fetch_index: &FetchIndex) -> FetchCoverageEntry {
    type EntryValues = (
        BTreeSet<Arc<String>>,
        BTreeSet<TestRef>,
        BTreeSet<Arc<String>>,
    );
    let mut by_fetch: HashMap<(&str, &str), EntryValues> = HashMap::new();
    for (route_file, fetches) in fetch_index {
        let route_file_arc = Arc::new(route_file.clone());
        for fetch_occ in fetches {
            if fetch_occ.dynamic || fetch_occ.unsupported {
                continue;
            }
            let key = (fetch_occ.method.as_str(), fetch_occ.path.as_str());
            by_fetch
                .entry(key)
                .or_insert_with(|| (Default::default(), Default::default(), Default::default()))
                .2
                .insert(Arc::clone(&route_file_arc));
        }
    }

    by_fetch
        .into_iter()
        .map(|((method, path), value)| ((method.to_string(), path.to_string()), value))
        .collect()
}

pub fn expand_fetch_edges(edges: &[Edge], fetch_index: &FetchIndex) -> Vec<Edge> {
    let mut fetch_edges = Vec::new();
    for edge in edges {
        let Edge::Route {
            test_file,
            test_name,
            describe_path,
            route_file,
            route,
            attribution: None,
            ..
        } = edge
        else {
            continue;
        };
        let Some(fetches) = fetch_index.get(route_file.as_ref()) else {
            continue;
        };
        for fetch_occ in fetches {
            if fetch_occ.dynamic || fetch_occ.unsupported {
                continue;
            }
            fetch_edges.push(fetch_edge(
                test_file,
                test_name,
                describe_path,
                route_file,
                route,
                fetch_occ,
            ));
        }
    }
    fetch_edges
}

fn fetch_edge(
    test_file: &Arc<String>,
    test_name: &Option<Arc<String>>,
    describe_path: &Arc<Vec<String>>,
    route_file: &Arc<String>,
    route: &Arc<String>,
    occ: &FetchOccurrence,
) -> Edge {
    let side = match &occ.side {
        FetchSide::Client => "client",
        FetchSide::Server => "server",
    };
    Edge::Fetch {
        test_file: test_file.clone(),
        test_name: test_name.clone(),
        describe_path: describe_path.clone(),
        route_file: route_file.clone(),
        route: route.clone(),
        method: occ.method.clone(),
        path: occ.path.clone(),
        side: side.to_string(),
        cached: occ.cached,
    }
}

#[cfg(test)]
mod tests;

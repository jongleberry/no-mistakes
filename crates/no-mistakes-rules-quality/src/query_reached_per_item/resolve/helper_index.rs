use super::{HashMap, Scan, Target};

pub(super) fn index_functions(scan: &Scan) -> HashMap<String, Result<Vec<Target>, ()>> {
    let mut counts = HashMap::<&str, usize>::new();
    for name in &scan.functions {
        *counts.entry(name.as_str()).or_insert(0) += 1;
    }
    let mut grouped: HashMap<&str, Vec<Target>> = HashMap::new();
    for (name, callee) in &scan.body_calls {
        grouped
            .entry(name.as_str())
            .or_default()
            .push(callee.clone());
    }
    counts
        .into_iter()
        .map(|(name, count)| {
            let calls = if count == 1 {
                Ok(grouped.remove(name).unwrap_or_default())
            } else {
                Err(())
            };
            (name.to_string(), calls)
        })
        .collect()
}

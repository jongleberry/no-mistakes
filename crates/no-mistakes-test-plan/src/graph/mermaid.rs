use super::{HashMap, HashSet, ImpactEdgeDetail};

fn escape_mermaid_label(s: &str) -> String {
    s.replace('\\', "\\\\")
        .replace('"', "\\\"")
        .replace('|', "&#124;")
        .replace('\n', " ")
}

pub(super) fn render_mermaid(
    nodes: &[String],
    edges: &[(String, String, String, Option<ImpactEdgeDetail>)],
    changed: &HashSet<String>,
    tests: &HashSet<String>,
) -> String {
    let mut out = String::new();
    out.push_str("graph TD\n");
    out.push_str("    classDef changed fill:#f96,stroke:#333,stroke-width:2px;\n");
    out.push_str("    classDef test fill:#9f6,stroke:#333,stroke-width:2px;\n\n");

    // Map node names to unique Mermaid IDs (e.g. n0, n1, ...)
    let mut node_ids = HashMap::new();
    for (i, node) in nodes.iter().enumerate() {
        let id = format!("n{}", i);
        node_ids.insert(node.clone(), id.clone());

        let label = escape_mermaid_label(node);

        let style_class = if changed.contains(node) {
            ":::changed"
        } else if tests.contains(node) {
            ":::test"
        } else {
            ""
        };

        out.push_str(&format!("    {}[\"{}\"]{}\n", id, label, style_class));
    }

    if !edges.is_empty() {
        out.push('\n');
        for (from, to, via, detail) in edges {
            let from_id = node_ids.get(from).cloned().unwrap_or_else(|| from.clone());
            let to_id = node_ids.get(to).cloned().unwrap_or_else(|| to.clone());
            out.push_str(&format!(
                "    {} -->|{}| {}\n",
                from_id,
                escape_mermaid_label(&edge_label(via, detail.as_ref())),
                to_id
            ));
        }
    }

    out
}

fn edge_label(via: &str, detail: Option<&ImpactEdgeDetail>) -> String {
    match detail {
        Some(ImpactEdgeDetail::VitestSetup { field }) => format!("{} ({})", via, field),
        Some(ImpactEdgeDetail::JsonAssetKey { keys }) => format!("{via} ({})", keys.join(", ")),
        Some(ImpactEdgeDetail::Resource { .. }) => via.to_string(),
        None => via.to_string(),
    }
}

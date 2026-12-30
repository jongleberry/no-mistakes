use anyhow::{Context, Result};
use no_mistakes_core::tests::{GraphArgs, GraphFormat};
use no_mistakes_core::tests::{ImpactEdgeDetail, ResourceCallSite, TestPlan};
use serde::Serialize;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::fs;
use std::process::ExitCode;

#[derive(Serialize, Debug, Clone, PartialEq, Eq)]
pub struct GraphJson {
    pub nodes: Vec<GraphNodeJson>,
    pub edges: Vec<GraphEdgeJson>,
}

#[derive(Serialize, Debug, Clone, PartialEq, Eq)]
pub struct GraphNodeJson {
    pub name: String,
    pub r#type: String, // "changed", "test", or "intermediate"
}

#[derive(Serialize, Debug, Clone, PartialEq, Eq)]
pub struct GraphEdgeJson {
    pub from: String,
    pub to: String,
    pub via: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub detail: Option<ImpactEdgeDetail>,
}

pub fn run(args: GraphArgs) -> Result<ExitCode> {
    let content = fs::read_to_string(&args.plan)
        .with_context(|| format!("Failed to read plan from {}", args.plan.display()))?;
    let plan = TestPlan::from_saved_json(&content).context("Failed to parse plan JSON.")?;

    let output = match args.format {
        GraphFormat::Json => serde_json::to_string(&graph_json(&plan)?)?,
        GraphFormat::Mermaid => graph_mermaid(&plan)?,
    };
    no_mistakes_core::invocation::commit_timeout()?;

    if let Some(ref out_path) = args.out {
        fs::write(out_path, &output)
            .with_context(|| format!("Failed to write graph to {}", out_path.display()))?;
    } else {
        println!("{}", output);
    }

    Ok(ExitCode::SUCCESS)
}

const _: fn(GraphArgs) -> Result<ExitCode> = run;

pub fn graph_json(plan: &TestPlan) -> Result<GraphJson> {
    let parts = graph_parts(plan)?;
    let mut nodes_json = Vec::new();
    for node in &parts.sorted_nodes {
        let r#type = if parts.changed_files.contains(node) {
            "changed"
        } else if parts.test_files.contains(node) {
            "test"
        } else {
            "intermediate"
        };
        nodes_json.push(GraphNodeJson {
            name: node.clone(),
            r#type: r#type.to_string(),
        });
    }

    let mut edges_json = Vec::new();
    for (from, to, via, detail) in &parts.sorted_edges {
        edges_json.push(GraphEdgeJson {
            from: from.clone(),
            to: to.clone(),
            via: via.clone(),
            detail: detail.clone(),
        });
    }

    Ok(GraphJson {
        nodes: nodes_json,
        edges: edges_json,
    })
}

pub fn graph_mermaid(plan: &TestPlan) -> Result<String> {
    let parts = graph_parts(plan)?;
    Ok(render_mermaid(
        &parts.sorted_nodes,
        &parts.sorted_edges,
        &parts.changed_files,
        &parts.test_files,
    ))
}

struct GraphParts {
    sorted_nodes: Vec<String>,
    sorted_edges: Vec<(String, String, String, Option<ImpactEdgeDetail>)>,
    changed_files: HashSet<String>,
    test_files: HashSet<String>,
}

fn graph_parts(plan: &TestPlan) -> Result<GraphParts> {
    plan.require_test_details()?;
    // 1. Collect all active nodes and edges from the plan reasons
    let mut changed_files = HashSet::new();
    let mut test_files = HashSet::new();
    let mut all_nodes = HashSet::new();
    let mut all_edges = BTreeMap::new(); // (from, to, via) -> debug provenance

    let unchanged_pages = no_mistakes_core::tests::unread_markdown::unchanged_pages(plan);
    for test in &plan.selected_tests {
        test_files.insert(test.test_file.clone());
        for reason in &test.reasons {
            if !unchanged_pages.contains(reason.changed_file.as_str()) {
                changed_files.insert(reason.changed_file.clone());
            }

            for i in 0..reason.path.len() {
                all_nodes.insert(reason.path[i].to_string());

                if i < reason.path.len() - 1 {
                    let from = reason.path[i].to_string();
                    let to = reason.path[i + 1].to_string();
                    let via = if i < reason.via.len() {
                        reason.via[i].clone()
                    } else {
                        "Dependency".to_string()
                    };
                    let detail = reason.via_details.get(i).cloned().flatten();
                    all_edges
                        .entry((from, to, via))
                        .and_modify(|existing| merge_edge_detail(existing, &detail))
                        .or_insert(detail);
                }
            }
        }
    }

    let mut sorted_nodes: Vec<String> = all_nodes.into_iter().collect();
    sorted_nodes.sort();

    let mut sorted_edges: Vec<(String, String, String, Option<ImpactEdgeDetail>)> = all_edges
        .into_iter()
        .map(|((from, to, via), detail)| (from, to, via, detail))
        .collect();
    sorted_edges.sort_by(|a, b| (&a.0, &a.1, &a.2).cmp(&(&b.0, &b.1, &b.2)));
    Ok(GraphParts {
        sorted_nodes,
        sorted_edges,
        changed_files,
        test_files,
    })
}

fn merge_edge_detail(existing: &mut Option<ImpactEdgeDetail>, incoming: &Option<ImpactEdgeDetail>) {
    let (
        Some(ImpactEdgeDetail::Resource {
            consumer_file: existing_consumer,
            call_sites: existing_sites,
        }),
        Some(ImpactEdgeDetail::Resource {
            consumer_file: incoming_consumer,
            call_sites: incoming_sites,
        }),
    ) = (existing.as_mut(), incoming)
    else {
        if existing.is_none() {
            *existing = incoming.clone();
        }
        return;
    };

    if existing_consumer != incoming_consumer {
        return;
    }
    merge_call_sites(existing_sites, incoming_sites);
}

fn merge_call_sites(existing: &mut Vec<ResourceCallSite>, incoming: &[ResourceCallSite]) {
    existing.extend(incoming.iter().cloned());
    existing.sort();
    existing.dedup();
}

mod mermaid;
use mermaid::render_mermaid;

#[cfg(test)]
#[path = "graph_tests.rs"]
mod tests;

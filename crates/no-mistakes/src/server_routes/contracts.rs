use crate::codebase::ts_resolver::ImportResolver;
use crate::codebase::ts_routes::matcher;
use crate::codebase::ts_source::is_test_file;
use crate::server_routes::graph::PreparedServerAnalysis;
use crate::server_routes::model::ProjectReport;
use crate::server_routes::source::relative_string;
use crate::server_routes::types::ServerRoute;
use globset::{GlobBuilder, GlobSet, GlobSetBuilder};
use serde::Serialize;
use std::collections::BTreeSet;
use std::path::Path;

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ServerContractsReport {
    pub routes: Vec<RouteContract>,
    pub diagnostics: Vec<super::Diagnostic>,
    pub client_refs: Vec<ClientContractRef>,
    pub mismatches: Vec<QueryParamMismatch>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub unjudged: Vec<UnjudgedContractRef>,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct RouteContract {
    pub file: String,
    pub line: usize,
    pub method: String,
    pub route: String,
    pub query_params: Vec<String>,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ClientContractRef {
    pub file: String,
    pub line: u32,
    pub route: String,
    pub query_params: Vec<String>,
    pub matched_route: Option<String>,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct QueryParamMismatch {
    pub file: String,
    pub line: u32,
    pub route: String,
    pub matched_route: String,
    pub missing_params: Vec<String>,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct UnjudgedContractRef {
    pub file: String,
    pub line: u32,
    pub route: String,
    pub query_params: Vec<String>,
    pub reason: String,
}

pub fn analyze_contracts(
    root: &Path,
    tsconfig_path: Option<&Path>,
    route_report: &ProjectReport,
    filters: &[String],
) -> anyhow::Result<ServerContractsReport> {
    let prepared = crate::server_routes::graph::prepare_analysis(root, tsconfig_path)?;
    analyze_contracts_with_prepared(&prepared, route_report, filters)
}

#[doc(hidden)]
pub fn analyze_contracts_with_prepared(
    prepared: &PreparedServerAnalysis,
    route_report: &ProjectReport,
    filters: &[String],
) -> anyhow::Result<ServerContractsReport> {
    let root = &prepared.root;
    let filter = build_filter(filters)?;
    let facts = crate::codebase::ts_source::facts::TsFactMap::from_iter_with_plan(
        prepared
            .source_files
            .iter()
            .filter(|path| !is_test_file(&relative_string(root, path)))
            .filter(|path| source_file_matches_filter(root, path, filter.as_ref()))
            .filter_map(|path| {
                prepared
                    .facts
                    .get(path)
                    .cloned()
                    .map(|facts| (path.clone(), facts))
            }),
        prepared.facts.plan(),
    );
    let visible = facts.keys().cloned().collect::<crate::fx::PathSet>();
    let graph_files = crate::codebase::dependencies::graph::GraphFiles::from_files(
        visible.iter().cloned().collect(),
    );
    let resolver =
        ImportResolver::new_in_session(&prepared.tsconfig, Some(&visible), &prepared.session);

    let mut client_refs = Vec::new();
    let mut mismatches = Vec::new();
    let mut unjudged = Vec::new();
    {
        let mut endpoints = false;
        let mut patterns: Vec<_> = route_report
            .routes
            .iter()
            .flat_map(|route| {
                endpoints |= filesystem_endpoint(route);
                route
                    .client_matching_patterns()
                    .map(move |pattern| (route, pattern))
            })
            .collect();
        // Filesystem routers prefer a concrete endpoint over a catch-all.
        // Leave the relative order of registration-based routes untouched.
        if endpoints {
            patterns.sort_by_key(|(route, _)| dynamic_endpoint(route));
        }
        let mut collector = ClientContractCollector {
            root,
            patterns: &patterns,
            endpoints,
            client_refs: &mut client_refs,
            mismatches: &mut mismatches,
            unjudged: &mut unjudged,
        };
        for (path, file_facts) in &facts {
            for route_ref in &file_facts.route_refs {
                collector.push(
                    path,
                    route_ref.line,
                    &route_ref.pattern,
                    route_ref.method.as_deref(),
                );
            }
            for (line, pattern) in
                crate::codebase::dependencies::graph::route_helper_ref_patterns_with_lines(
                    path,
                    file_facts,
                    &facts,
                    &resolver,
                    &graph_files,
                )
            {
                collector.push(path, line, &pattern, Some("GET"));
            }
        }
    }

    let mut routes: Vec<RouteContract> = route_report
        .routes
        .iter()
        .map(|route| RouteContract {
            file: route.file.clone(),
            line: route.line,
            method: route.method.clone(),
            route: route.route.clone(),
            query_params: route.query_params.clone(),
        })
        .collect();
    routes.sort_by(|a, b| (&a.route, &a.method, &a.file).cmp(&(&b.route, &b.method, &b.file)));
    client_refs.sort_by(|a, b| (&a.file, a.line, &a.route).cmp(&(&b.file, b.line, &b.route)));
    mismatches.sort_by(|a, b| (&a.file, a.line, &a.route).cmp(&(&b.file, b.line, &b.route)));
    unjudged.sort_by(|a, b| {
        (&a.file, a.line, &a.route, &a.query_params).cmp(&(
            &b.file,
            b.line,
            &b.route,
            &b.query_params,
        ))
    });

    Ok(ServerContractsReport {
        routes,
        diagnostics: route_report.diagnostics.clone(),
        client_refs,
        mismatches,
        unjudged,
    })
}

include!("contracts_helpers.rs");
include!("contracts_endpoints.rs");

include!("contracts_scope.rs");

#[cfg(all(test, any(nm_shard_all, nm_shard_2)))]
#[path = "contracts_test_support.rs"]
mod test_support;

#[cfg(all(test, any(nm_shard_all, nm_shard_2)))]
#[path = "contracts_tests.rs"]
mod contracts_tests;

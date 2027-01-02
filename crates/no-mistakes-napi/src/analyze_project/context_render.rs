fn server_filters(report_type: &str, root: &Path, options: &ProjectOptions) -> Result<Vec<String>> {
    if report_type == "serverContracts" {
        return crate::project::server_contract_filters(root, options);
    }
    Ok(options.filters.clone())
}

fn render_server_report(
    report_type: &str,
    options: &ProjectOptions,
    root: &Path,
    prepared: &no_mistakes::server_routes::PreparedServerAnalysis,
    report: &no_mistakes::server_routes::ProjectReport,
    indexed: Option<&no_mistakes::server_routes::PreparedProjectReport>,
    filters: &[String],
) -> Result<Box<RawValue>> {
    if report_type != "serverRoutes" && report_type != "serverContracts" {
        report.warn_diagnostics(&[]);
    }
    match report_type {
        "serverRoutes" => Ok(json_raw(report)),
        "serverRouteList" => {
            let files = crate::options::project_roots(options);
            let files = report.resolve_roots(root, &files)?;
            let routes = report.routes_named(&files);
            Ok(json_raw(&crate::project::RouteView::routes(
                options, report, routes,
            )))
        }
        "serverRouteEdges" => {
            let roots = crate::options::project_roots(options);
            let indexed = indexed.expect("typed server traversal is prepared");
            let depth = no_mistakes::cli::root_scoped_edge_depth(&roots, options.depth);
            let roots = indexed.resolve_roots(root, &roots)?;
            let edges = indexed.edge_view(&roots, depth);
            Ok(json_raw(&crate::project::RouteView::edges(
                options, report, edges,
            )))
        }
        "serverRouteRelated" => {
            let roots = crate::options::project_roots(options);
            if roots.is_empty() {
                bail!("files or roots must contain at least one entry");
            }
            let direction = crate::options::parse_server_direction(options.direction.as_deref())?;
            let indexed = indexed.expect("typed server traversal is prepared");
            let roots = indexed.resolve_roots(root, &roots)?;
            let edges = indexed.related(&roots, direction);
            Ok(json_raw(&crate::project::RouteView::edges(
                options, report, edges,
            )))
        }
        "serverContracts" => {
            let contracts = no_mistakes::server_routes::analyze_contracts_with_prepared(
                prepared, report, filters,
            )?;
            contracts.warn_diagnostics();
            Ok(json_raw(&contracts))
        }
        _ => bail!("unknown server report type: {report_type}"),
    }
}

fn render_playwright_report(
    report_type: &str,
    options: &PlaywrightOptions,
    root: &Path,
    analysis: &no_mistakes::playwright::analysis::types::Analysis,
) -> Result<Box<RawValue>> {
    let files = options.files.iter().map(PathBuf::from).collect::<Vec<_>>();
    match report_type {
        "playwrightCheck" => Ok(json_raw(&analysis.named(&analysis.coverage))),
        "playwrightEdges" => Ok(json_raw(&analysis.named(&analysis.edges))),
        "playwrightRelated" => {
            if files.is_empty() {
                bail!("files must contain at least one file");
            }
            let related = no_mistakes::playwright::analysis::output::build_related_report(
                root,
                analysis.edges.candidates(),
                &files,
            );
            Ok(json_raw(&analysis.named(&related)))
        }
        "playwrightTests" => {
            let tests = no_mistakes::playwright::analysis::test_report::build_tests_report(
                analysis.edges.candidates(),
                &files,
                root,
            );
            Ok(json_raw(&analysis.named(&tests)))
        }
        _ => bail!("unknown Playwright report type: {report_type}"),
    }
}

fn json_raw<T: serde::Serialize + ?Sized>(value: &T) -> Box<RawValue> {
    json_raw_report(value)
}

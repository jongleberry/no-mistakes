fn print_route_diagnostics(report: &ProjectReport, files: &[String]) {
    let filters: std::collections::HashSet<_> = files.iter().map(String::as_str).collect();
    for diagnostic in &report.diagnostics {
        if filters.is_empty() || filters.contains(diagnostic.file.as_str()) {
            eprintln!(
                "warning: {}:{}: {}",
                diagnostic.file, diagnostic.line, diagnostic.message
            );
        }
    }
}

fn print_routes(report: &ProjectReport, files: &[String], format: Format) -> Result<()> {
    print_route_diagnostics(report, files);
    let routes = report.routes_named(files);
    match format {
        Format::Json => print_json(&routes),
        Format::Yml => println!("{}", serde_yaml::to_string(&routes)?),
        Format::Md => {
            println!("# Server routes");
            for route in &routes {
                println!("- `{}` {} `{}`", route.file, route.method, route.route);
            }
        }
        Format::Paths => {
            let files: BTreeSet<&str> = routes.iter().map(|r| r.file.as_str()).collect();
            for f in files {
                println!("{f}");
            }
        }
        Format::Human => {
            for route in &routes {
                println!("{} {} -> {}", route.method, route.file, route.route);
            }
        }
    }
    Ok(())
}

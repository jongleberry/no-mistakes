fn print_routes(report: &ProjectReport, files: &[String], format: Format) -> Result<()> {
    for diagnostic in &report.diagnostics {
        if files.is_empty() || files.contains(&diagnostic.file) {
            eprintln!(
                "warning: {}:{}: {}",
                diagnostic.file, diagnostic.line, diagnostic.message
            );
        }
    }
    let routes: Vec<&ServerRoute> = if files.is_empty() {
        report.routes.iter().collect()
    } else {
        report
            .routes
            .iter()
            .filter(|r| files.iter().any(|f| f == &r.file || f == &r.route))
            .collect()
    };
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

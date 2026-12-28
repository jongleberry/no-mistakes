fn extend_dotnet_http_client_files<'a>(
    facts: Option<&'a crate::codebase::dotnet::DotnetFactMap>,
    files: &mut Vec<HttpClientFile<'a>>,
) {
    files.extend(
        facts
            .into_iter()
            .flat_map(|facts| facts.files.values())
            .map(|file| HttpClientFile {
                path: file.path.as_path(),
                calls: &file.http_calls,
                call_facts: &file.http_call_facts,
                routes: &file.route_handlers,
                route_facts: &file.routes,
            }),
    );
}

fn extend_swift_http_client_files<'a>(
    facts: Option<&'a crate::codebase::swift::SwiftFactMap>,
    allow_swift_routes: bool,
    files: &mut Vec<HttpClientFile<'a>>,
) {
    files.extend(
        facts
            .into_iter()
            .flat_map(|facts| facts.files.values())
            .map(|file| HttpClientFile {
                path: file.path.as_path(),
                calls: &[],
                call_facts: &file.http_call_facts,
                routes: &[],
                route_facts: if allow_swift_routes {
                    &file.routes
                } else {
                    &[]
                },
            }),
    );
}

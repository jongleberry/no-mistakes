/// Queue, server and React reports read facts for every file of the scope.
fn has_domain_report(options: &AnalyzeProjectOptions) -> bool {
    has_server_report(options)
        || options.reports.iter().any(|request| {
            matches!(
                request.report_type.as_str(),
                "queues"
                    | "queueEdges"
                    | "queueRelated"
                    | "queueCheck"
                    | "reactAnalyze"
                    | "reactCheck"
                    | "reactUsages"
            )
        })
}

/// The files that domain reports of one scope read, and the facts that the
/// primary request does not collect for them.
///
/// `check` narrows the primary files to what its rules need, and targets of
/// other reports widen them. Neither may change a domain report, so its file
/// list is the discovered one, taken before other reports add their targets.
struct DomainFactPlan {
    /// `None` when the primary facts already cover exactly the domain files.
    files: Option<Vec<PathBuf>>,
    missing: ScopeFactPlan,
}

impl DomainFactPlan {
    fn new(
        discovered: Option<Vec<PathBuf>>,
        primary: &[PathBuf],
        plan: no_mistakes::codebase::check_facts::CheckFactPlan,
        sources: std::sync::Arc<no_mistakes::codebase::ts_source::SourceStore>,
    ) -> Self {
        let files = discovered.filter(|files| files != primary);
        let missing = no_mistakes::codebase::check_facts::into_ordered_path_exclusion(
            files.clone().unwrap_or_default(),
            primary,
            &[],
        );
        Self {
            files,
            missing: ScopeFactPlan {
                files: missing,
                graph_files: Vec::new(),
                plan,
                playwright: None,
                sources,
            },
        }
    }
}

fn discovered_domain_files(
    options: &AnalyzeProjectOptions,
    traversal: &SharedTraversalContext,
) -> Option<Vec<PathBuf>> {
    has_domain_report(options).then(|| {
        let mut files = traversal.graph_files().all().to_vec();
        files.sort();
        files
    })
}

impl PreparedScope {
    fn domain_facts(&self) -> &no_mistakes::codebase::check_facts::CheckFactMap {
        self.domain_facts.as_ref().unwrap_or(&self.facts)
    }
}

pub(super) fn artifact_report(
    request: &AnalyzeReportRequest,
    options: &AnalyzeProjectOptions,
) -> Result<Box<RawValue>> {
    let json = super::options::command_options(request, options)?;
    napi_raw(crate::tests_audit_json_impl(json))
}

impl AnalyzeProjectContext {
    pub(super) fn command_report(
        &self,
        request: &AnalyzeReportRequest,
        options: &AnalyzeProjectOptions,
    ) -> Result<Box<RawValue>> {
        let scope = self.scope(request, options)?;
        if request.report_type == "ciTopology" {
            return scope.ci_topology_report(request, &scope.options);
        }
        if request.report_type == "staticCallProperties" {
            return scope.static_call_properties_report(request);
        }
        if request.report_type == "stringLiterals" {
            return scope.string_literals_report(request);
        }
        if request.report_type == "sqlRelations" {
            return scope.sql_relations_report(request);
        }
        if request.report_type == "callSites" {
            return scope.call_sites_report(request, &scope.options);
        }
        if request.report_type == "deadExports" {
            return scope.dead_exports_report(request, &scope.options);
        }
        run_command_report(request, &scope.options)
    }
}

impl PreparedScope {
    fn lang_symbols_report(
        &self,
        args: &no_mistakes::codebase::symbols::SymbolsArgs,
    ) -> Result<Box<RawValue>> {
        let sources = self.traversal.source_store();
        let session = self.traversal.session_arc();
        let ctx = no_mistakes::codebase::queries::lang_refs::PreparedLangContext {
            root: self.traversal.root(),
            config: self.traversal.config(),
            visible_paths: self.traversal.visible_paths(),
            sources: &sources,
            session: &session,
        };
        let output =
            no_mistakes::codebase::queries::lang_refs::symbols_json_with_prepared(args, ctx)?
                .context("language symbols JSON")?;
        json_raw_text(output)
    }

    fn lang_call_sites_report(&self, file: &Path, export_name: &str) -> Result<Box<RawValue>> {
        let sources = self.traversal.source_store();
        let session = self.traversal.session_arc();
        let ctx = no_mistakes::codebase::queries::lang_refs::PreparedLangContext {
            root: self.traversal.root(),
            config: self.traversal.config(),
            visible_paths: self.traversal.visible_paths(),
            sources: &sources,
            session: &session,
        };
        let report = no_mistakes::codebase::queries::call_sites::language_report_with_prepared(
            file,
            export_name,
            ctx,
        )?
        .context("language call-sites report")?;
        Ok(json_raw_report(&report))
    }

    fn dead_exports_report(
        &self,
        request: &AnalyzeReportRequest,
        options: &AnalyzeProjectOptions,
    ) -> Result<Box<RawValue>> {
        let json = super::options::command_options(request, options)?;
        if let Some(file_str) = json.get("file").and_then(Value::as_str) {
            let file = authoritative_path(self.traversal.root(), PathBuf::from(file_str));
            if !file_str.trim().is_empty()
                && no_mistakes::codebase::queries::lang_refs::is_language_file(&file)
            {
                let names: Vec<String> = json
                    .get("names")
                    .cloned()
                    .map(serde_json::from_value)
                    .transpose()?
                    .unwrap_or_default();
                let sources = self.traversal.source_store();
                let session = self.traversal.session_arc();
                let ctx = no_mistakes::codebase::queries::lang_refs::PreparedLangContext {
                    root: self.traversal.root(),
                    config: self.traversal.config(),
                    visible_paths: self.traversal.visible_paths(),
                    sources: &sources,
                    session: &session,
                };
                let report =
                    no_mistakes::codebase::queries::dead_exports::language_report_with_prepared(
                        &file, &names, ctx,
                    )?
                    .context("language dead-exports report")?;
                return Ok(json_raw_report(&report));
            }
        }
        run_command_report(request, options)
    }
}

fn request_has_language_file(request: &AnalyzeReportRequest, options: &AnalyzeProjectOptions) -> bool {
    match request.report_type.as_str() {
        "symbols" => super::symbols_options(request, options)
            .ok()
            .and_then(|raw| serde_json::from_str::<crate::options::SymbolOptions>(&raw).ok())
            .is_some_and(|p| {
                no_mistakes::codebase::queries::lang_refs::requests_language_file(&p.files)
            }),
        "callSites" => super::options::command_options(request, options)
            .ok()
            .and_then(|raw| serde_json::from_value::<crate::queries::CallSitesOptions>(raw).ok())
            .is_some_and(|p| {
                no_mistakes::codebase::queries::lang_refs::is_language_file(Path::new(&p.file))
            }),
        _ => false,
    }
}

fn run_command_report(
    request: &AnalyzeReportRequest,
    options: &AnalyzeProjectOptions,
) -> Result<Box<RawValue>> {
    let json = super::options::command_options(request, options)?;
    let config = options.config.as_deref().map(Path::new);
    match request.report_type.as_str() {
        "importers" => napi_raw(crate::queries::importers_json_impl_with_config(json, config)),
        "exportsOf" => napi_raw(crate::queries::exports_of_json_impl_with_config(json, config)),
        "deadExports" => napi_raw(crate::queries::dead_exports_json_impl_with_config(json, config)),
        "callSites" => napi_raw(crate::queries::call_sites_json_impl(json)),
        "resolveCheck" => napi_raw(crate::queries::resolve_check_json_impl_with_config(json, config)),
        "fetches" => napi_raw(crate::fetches_json_impl(json)),
        "dataPw" => napi_raw(crate::data_pw_json_impl(json)),
        "registryExtension" => napi_raw(crate::registry_extension_json_impl(json)),
        "testsPlan" => napi_raw(crate::tests_plan_json_impl(json)),
        "testsImpact" => napi_raw(crate::tests_impact_json_impl(json)),
        "testsTargets" => napi_raw(crate::tests_targets_json_impl(json)),
        "testsWhy" => napi_raw(crate::tests_why_json_impl(json)),
        "testsComment" => napi_string(crate::tests_comment_markdown_impl(json)),
        "testsGraph" => napi_raw(crate::tests_graph_json_impl(json)),
        "testsGraphMermaid" => napi_string(crate::tests_graph_mermaid_impl(json)),
        "lockfileDiff" => napi_raw(crate::lockfile_diff_json_impl(json)),
        "ciImpact" => napi_raw(crate::ci_impact_json_impl(json)),
        "ciEnv" => napi_raw(crate::ci_env_json_impl(json)),
        "impactedChecks" => napi_raw(crate::impacted_checks_json_impl(json)),
        "infraResourceRefs" => napi_raw(
            crate::infra_swift::infra_resource_refs_json_impl(json),
        ),
        "infraOutputs" => napi_raw(crate::infra_swift::infra_outputs_json_impl(json)),
        "infraTestFor" => napi_raw(crate::infra_swift::infra_test_for_json_impl(json)),
        "swiftImporters" => napi_raw(crate::infra_swift::swift_importers_json_impl(
            json,
        )),
        "swiftTestTargets" => napi_raw(crate::infra_swift::swift_test_targets_json_impl(
            json,
        )),
        "validateMermaidMarkdown" => mermaid_report(json),
        other => bail!("unknown analyzeProject report type: {other}"),
    }
}

fn mermaid_report(json: serde_json::Value) -> Result<Box<RawValue>> {
    #[cfg(feature = "mermaid-validation")]
    {
        napi_raw(crate::validate_mermaid_markdown_json_impl(json))
    }
    #[cfg(not(feature = "mermaid-validation"))]
    {
        let _ = json;
        bail!("validateMermaidMarkdown requires the mermaid-validation feature")
    }
}

fn napi_raw(result: napi::Result<String>) -> Result<Box<RawValue>> {
    let json = result.map_err(|error| anyhow::anyhow!("{}", error.reason))?;
    Ok(RawValue::from_string(json)?)
}

fn napi_string(result: napi::Result<String>) -> Result<Box<RawValue>> {
    let value = result.map_err(|error| anyhow::anyhow!("{}", error.reason))?;
    Ok(RawValue::from_string(no_mistakes::cli::json_string(&value))?)
}

pub(super) fn command_options(
    request: &AnalyzeReportRequest,
    options: &AnalyzeProjectOptions,
) -> AnyhowResult<Value> {
    let flags = command_merge_flags(&request.report_type);
    merged_command_options(request, options, flags)
}

#[derive(Clone, Copy)]
struct CommandMergeFlags {
    root: bool,
    tsconfig: bool,
    config: bool,
}

pub(super) fn command_needs_config(request: &AnalyzeReportRequest) -> bool {
    match request.report_type.as_str() {
        // These modes read project settings even though they take no config option.
        "sqlRelations" => true,
        "importers" => request.options.get("tests").and_then(Value::as_bool) == Some(true),
        "callSites" | "deadExports" => request
            .options
            .get("file")
            .and_then(Value::as_str)
            .map(std::path::Path::new)
            .is_some_and(no_mistakes::codebase::queries::lang_refs::is_language_file),
        kind => command_merge_flags(kind).config,
    }
}

fn command_merge_flags(report_type: &str) -> CommandMergeFlags {
    match report_type {
        "importers" | "exportsOf" | "deadExports" | "callSites" | "resolveCheck" => {
            CommandMergeFlags {
                root: true,
                tsconfig: true,
                config: false,
            }
        }
        // These queries have neither option: the first three resolve nothing.
        "stringLiterals" | "sqlRelations" | "staticCallProperties" | "registryExtension"
        | "lockfileDiff" => CommandMergeFlags {
            root: true,
            tsconfig: false,
            config: false,
        },
        "fetches"
        | "dataPw"
        | "ciImpact"
        | "ciEnv"
        | "ciTopology"
        | "infraResourceRefs"
        | "infraOutputs"
        | "infraTestFor"
        | "swiftImporters"
        | "swiftTestTargets"
        | "testsTargets" => CommandMergeFlags {
            root: true,
            tsconfig: false,
            config: true,
        },
        "testsPlan" | "testsImpact" | "testsWhy" | "impactedChecks" => CommandMergeFlags {
            root: true,
            tsconfig: true,
            config: true,
        },
        _ => CommandMergeFlags {
            root: false,
            tsconfig: false,
            config: false,
        },
    }
}

fn merged_command_options(
    request: &AnalyzeReportRequest,
    options: &AnalyzeProjectOptions,
    flags: CommandMergeFlags,
) -> AnyhowResult<Value> {
    let mut map = request.options.clone();
    if flags.root {
        if let Some(root) = &options.root {
            map.entry("root".to_string())
                .or_insert_with(|| Value::String(root.clone()));
        }
    }
    if flags.tsconfig {
        if let Some(tsconfig) = &options.tsconfig {
            if !map.contains_key("tsconfig") {
                map.insert(
                    "tsconfig".to_string(),
                    Value::String(forwarded_tsconfig(options, tsconfig)?),
                );
            }
        }
    }
    if flags.config {
        if let Some(config) = &options.config {
            if !map.contains_key("config") {
                map.insert(
                    "config".to_string(),
                    Value::String(forwarded_config(options, config)?),
                );
            }
        }
    }
    Ok(Value::Object(map))
}

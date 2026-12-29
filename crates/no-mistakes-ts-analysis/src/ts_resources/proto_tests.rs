use super::tests::facts;
use super::{ResourceCallKind, ResourceDiagnosticKind, ResourcePathBase};

#[test]
fn extracts_static_protobuf_runtime_reads_and_reports_dynamic_paths() {
    let facts = facts(include_str!(
        "../../../../fixtures/test-plan/resource-impact/extractor-protobuf.ts"
    ));
    let actual_calls: Vec<_> = facts
        .calls
        .iter()
        .map(|call| {
            (
                call.kind,
                call.path.value.as_str(),
                call.path.base.clone(),
                call.function_scope.as_deref(),
            )
        })
        .collect();
    assert_eq!(
        actual_calls,
        vec![
            (
                ResourceCallKind::ReadFile,
                "./cjs-async.proto",
                ResourcePathBase::SourceModule,
                Some("loadProtoLoaderVariants"),
            ),
            (
                ResourceCallKind::ReadFileSync,
                "./cjs-sync.proto",
                ResourcePathBase::SourceModule,
                Some("loadProtoLoaderVariants"),
            ),
            (
                ResourceCallKind::ReadFileSync,
                "./ns-sync.proto",
                ResourcePathBase::SourceModule,
                Some("loadProtoLoaderVariants"),
            ),
            (
                ResourceCallKind::ReadFileSync,
                "./inline-loader.proto",
                ResourcePathBase::SourceModule,
                Some("loadProtoLoaderVariants"),
            ),
            (
                ResourceCallKind::ReadFileSync,
                "./esm-sync.proto",
                ResourcePathBase::SourceModule,
                Some("loadProtoLoaderVariants"),
            ),
            (
                ResourceCallKind::ReadFileSync,
                "./a.proto",
                ResourcePathBase::SourceModule,
                Some("loadProtoLoaderVariants"),
            ),
            (
                ResourceCallKind::ReadFileSync,
                "./b.proto",
                ResourcePathBase::SourceModule,
                Some("loadProtoLoaderVariants"),
            ),
            (
                ResourceCallKind::ReadFileSync,
                "./saved.proto",
                ResourcePathBase::SourceModule,
                Some("loadProtoLoaderVariants"),
            ),
            (
                ResourceCallKind::ReadFileSync,
                "./static-in-mixed.proto",
                ResourcePathBase::SourceModule,
                Some("loadProtoLoaderVariants"),
            ),
            (
                ResourceCallKind::ReadFileSync,
                "./root-sync.proto",
                ResourcePathBase::SourceModule,
                Some("loadProtobufJsVariants"),
            ),
            (
                ResourceCallKind::ReadFile,
                "./root-async.proto",
                ResourcePathBase::SourceModule,
                Some("loadProtobufJsVariants"),
            ),
            (
                ResourceCallKind::ReadFileSync,
                "./bound-root.proto",
                ResourcePathBase::SourceModule,
                Some("loadProtobufJsVariants"),
            ),
            (
                ResourceCallKind::ReadFileSync,
                "top-level.proto",
                ResourcePathBase::AnalysisRoot,
                Some("loadProtobufJsVariants"),
            ),
            (
                ResourceCallKind::ReadFileSync,
                "./inline-pb.proto",
                ResourcePathBase::SourceModule,
                Some("loadProtobufJsVariants"),
            ),
        ]
    );
    assert_eq!(
        facts
            .diagnostics
            .iter()
            .map(|diagnostic| (
                diagnostic.kind,
                diagnostic.line,
                diagnostic.function_scope.as_deref(),
            ))
            .collect::<Vec<_>>(),
        vec![
            (
                ResourceDiagnosticKind::DynamicPath,
                19,
                Some("loadProtoLoaderVariants"),
            ),
            (
                ResourceDiagnosticKind::DynamicPath,
                20,
                Some("loadProtoLoaderVariants"),
            ),
            (
                ResourceDiagnosticKind::DynamicPath,
                46,
                Some("negativeControls"),
            ),
        ]
    );
}

#[test]
fn only_grpc_relative_files_use_the_ordered_include_directories() {
    let facts = facts(include_str!(
        "../../../../fixtures/test-plan/resource-impact/extractor-proto-options.ts"
    ));
    let calls: Vec<_> = facts
        .calls
        .iter()
        .map(|call| {
            let paths = call
                .path
                .include_paths()
                .map(|path| path.value)
                .collect::<Vec<_>>();
            (call.path.value.as_str(), paths)
        })
        .collect();
    assert_eq!(
        calls,
        [
            (
                "a.proto",
                vec!["first/a.proto".to_string(), "second/a.proto".to_string()]
            ),
            (
                "b.proto",
                vec!["first/b.proto".to_string(), "second/b.proto".to_string()]
            ),
            ("c.proto", vec!["./schemas/c.proto".to_string()]),
            ("d.proto", vec!["schemas/d.proto".to_string()]),
            ("./absolute.proto", vec![]),
            ("empty.proto", vec![]),
            ("ordinary.proto", vec![]),
            ("pb.proto", vec![]),
            ("namespace.proto", vec![]),
            ("inline.proto", vec![]),
            ("root.proto", vec![]),
            (
                "local.proto",
                vec![
                    "./local.proto".to_string(),
                    "./local.proto".to_string(),
                    "local.proto".to_string()
                ]
            ),
        ]
    );
    assert_eq!(
        facts
            .diagnostics
            .iter()
            .map(|d| (d.kind, d.line))
            .collect::<Vec<_>>(),
        [11, 12, 13, 14, 15].map(|line| (ResourceDiagnosticKind::DynamicPath, line))
    );
}

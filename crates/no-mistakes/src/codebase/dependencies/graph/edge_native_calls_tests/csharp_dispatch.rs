use super::super::{GraphBuildPlan, ResolvedCallTarget};
use super::{build_native_graph, fixture_dir, rel, sites_in_caller};

fn native_plan() -> GraphBuildPlan {
    GraphBuildPlan {
        native_calls: true,
        ..Default::default()
    }
}

#[test]
fn scoped_calls_select_only_referenced_declarations() {
    let root = fixture_dir("dispatch");
    let file = rel(&root, "Outbox/Job.cs");
    let graph = build_native_graph(&root, native_plan());
    let sites = sites_in_caller(&graph, &file, "Outbox.Job.Run");
    let expected = [
        "Parcel.Mailer.Send(string)",
        "Parcel.Mailer.Send(int)",
        "Parcel.Queue.Send",
        "Parcel.Mailer..ctor(string)",
        "Parcel.Mailer.Send(int)",
        "Parcel.Mailer.Send(string)",
        "Parcel.Mailer.Send(int)",
        "Parcel.Mailer.Send(string)",
        "Parcel.Route.Send",
        "Parcel.Tools.Dispatch(int)",
        "Parcel.Tools.Dispatch(string)",
        "Parcel.Mailer..ctor(int)",
        "Parcel.Mailer.Send(string)",
        "Parcel.Tools.Dispatch(bool)",
        "Parcel.Tools.Dispatch(char)",
        "Parcel.Tools.Dispatch(int)",
        "Parcel.Tools.Dispatch(int)",
    ];
    let actual: Vec<_> = sites
        .iter()
        .map(|site| match &site.target {
            ResolvedCallTarget::ModuleExport {
                repository_target: Some((path, scope)),
                ..
            } if path == &rel(&root, "Parcel/Delivery.cs") => scope.as_str(),
            _ => "?",
        })
        .collect();
    assert_eq!(actual, expected);
    for (caller, scopes) in [
        ("Outbox.Job.Create", vec!["Parcel.Mailer..ctor(int)"]),
        (
            "Outbox.Job.Replace",
            vec![
                "Parcel.Mailer..ctor(string)",
                "Parcel.Mailer.Send(int)",
                "Parcel.Mailer..ctor(int)",
            ],
        ),
    ] {
        let targets: Vec<_> = sites_in_caller(&graph, &file, caller)
            .into_iter()
            .map(|site| match &site.target {
                ResolvedCallTarget::ModuleExport {
                    repository_target: Some((_, scope)),
                    ..
                } => scope.as_str(),
                _ => "?",
            })
            .collect();
        assert_eq!(targets, scopes);
    }
    for scope in ["Parcel.Mailer..ctor(int)", "Parcel.Mailer..ctor(string)"] {
        assert!(graph.call_sites_in_file(&file).iter().any(|site|
            site.caller.is_none() && matches!(&site.target, ResolvedCallTarget::ModuleExport {repository_target: Some((_, target)), ..} if target == scope)));
    }
}

#[test]
fn runtime_dispatch_stays_unknown() {
    let root = fixture_dir("dispatch");
    let file = rel(&root, "Outbox/Job.cs");
    let graph = build_native_graph(&root, native_plan());
    let sites = sites_in_caller(&graph, &file, "Outbox.Job.Indirect");
    assert_eq!(sites.len(), 7);
    for site in sites {
        assert_eq!(
            site.target,
            ResolvedCallTarget::Unknown,
            "{}",
            site.source_callee
        );
        assert!(site.target_node.is_none());
        assert!(graph.native_unknown_reason(site).is_some());
    }
}

#[test]
fn missing_project_is_diagnosed_only_on_demand() {
    let root = fixture_dir("dispatch");
    let path = rel(&root, "Missing/Missing.csproj");
    assert!(build_native_graph(&root, GraphBuildPlan::default())
        .parse_error(&path)
        .is_none());
    assert!(build_native_graph(&root, native_plan())
        .parse_error(&path)
        .is_some());
}

#[test]
fn syntax_recovery_uses_exact_caller() {
    let root = fixture_dir("dotnet");
    let file = rel(&root, "src/App/OverloadGaps.cs");
    let graph = build_native_graph(&root, native_plan());
    for method in [".ctor", "Apply"] {
        for ty in ["int", "string"] {
            let scope = format!("Demo.App.Stamp.{method}({ty})");
            let site = sites_in_caller(&graph, &file, &scope)[0];
            let gaps = graph.relevant_native_syntax_gaps(&file, Some(&scope), site.offset as usize);
            assert_eq!(gaps.len(), usize::from(ty == "int"), "{scope}");
        }
    }
}

#[test]
fn nullable_values_passing_modes_and_external_invoke() {
    let root = fixture_dir("dispatch");
    let file = rel(&root, "Outbox/MoreCalls.cs");
    let graph = build_native_graph(&root, native_plan());
    let sites = sites_in_caller(&graph, &file, "Outbox.MoreCalls.Run");
    assert_eq!(sites.len(), 5);
    let targets: Vec<_> = sites
        .iter()
        .map(|site| match &site.target {
            ResolvedCallTarget::RepositoryFunction {
                file: target,
                scope,
            } if target == &file => scope.as_str(),
            ResolvedCallTarget::ModuleExport {
                specifier,
                export_path,
                repository_target: None,
                ..
            } if specifier == "System.Reflection" => export_path.as_str(),
            _ => "?",
        })
        .collect();
    assert_eq!(
        targets,
        [
            "Outbox.MoreCalls.Pick(int?)",
            "Outbox.MoreCalls.Pick(int)",
            "Outbox.MoreCalls.Write(long)",
            "Outbox.MoreCalls.Write(int)",
            "MethodInfo.Invoke"
        ]
    );
}

#[test]
fn async_new_targets_the_result_type() {
    let root = fixture_dir("dispatch");
    let file = rel(&root, "Outbox/MoreCalls.cs");
    let graph = build_native_graph(&root, native_plan());
    for (caller, expected) in [
        ("Outbox.MoreCalls.Build", "Parcel.Mailer..ctor(int)"),
        ("Outbox.MoreCalls.Create", "Parcel.Mailer..ctor(string)"),
    ] {
        let sites = sites_in_caller(&graph, &file, caller);
        let site = sites
            .iter()
            .find(|s| {
                s.invocation == crate::codebase::dependencies::extract::InvocationKind::Construct
            })
            .unwrap();
        assert!(
            matches!(&site.target,ResolvedCallTarget::ModuleExport {repository_target: Some((path, scope)), ..}
            if path==&rel(&root,"Parcel/Delivery.cs") && scope==expected),
            "{:?}",
            site.target
        );
    }
}

#[test]
fn access_precedes_overload_ranking_and_builtin_receivers_keep_clr_names() {
    let root = fixture_dir("dispatch");
    let file = rel(&root, "Outbox/Access.cs");
    let graph = build_native_graph(&root, native_plan());
    let targets: Vec<_> = graph
        .call_sites_in_file(&file)
        .iter()
        .map(|site| match &site.target {
            ResolvedCallTarget::RepositoryFunction { scope, .. } => scope.as_str(),
            ResolvedCallTarget::ModuleExport {
                specifier,
                export_path,
                repository_target: None,
                ..
            } if specifier == "System" => export_path.as_str(),
            _ => "?",
        })
        .collect();
    assert_eq!(
        targets,
        [
            "Outbox.Meter.Record(int)",
            "Outbox.Meter.Record(long)",
            "Int32.ToString",
            "Boolean.ToString",
            "String.Trim"
        ]
    );
}

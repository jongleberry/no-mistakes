use super::super::{GraphBuildPlan, ResolvedCallTarget};
use super::{build_native_graph, fixture_dir, rel, sites_in_caller};

pub(super) fn native_plan() -> GraphBuildPlan {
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
                repository_target: Some(repo_target),
                ..
            } if repo_target.0.as_ref() == rel(&root, "Parcel/Delivery.cs").as_path() => repo_target.1.as_ref(),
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
                    repository_target: Some(repo_target),
                    ..
                } => repo_target.1.as_ref(),
                _ => "?",
            })
            .collect();
        assert_eq!(targets, scopes);
    }
    for scope in ["Parcel.Mailer..ctor(int)", "Parcel.Mailer..ctor(string)"] {
        assert!(graph.call_sites_in_file(&file).iter().any(|site|
            site.caller.is_none() && matches!(&site.target, ResolvedCallTarget::ModuleExport {repository_target: Some(repo_target), ..} if repo_target.1.as_ref() == scope)));
    }
}

#[test]
fn runtime_dispatch_stays_unknown() {
    let root = fixture_dir("dispatch");
    let file = rel(&root, "Outbox/Job.cs");
    let graph = build_native_graph(&root, native_plan());
    let sites = sites_in_caller(&graph, &file, "Outbox.Job.Indirect");
    assert_eq!(sites.len(), 8);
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
    for (name, expected) in [
        ("OverloadGaps.cs", "Demo.App.Unrelated"),
        ("NamespaceGaps.cs", "Demo.Packing.Label<1>"),
    ] {
        let source = rel(&root, &format!("src/App/{name}"));
        assert!(
            graph
                .native_syntax_gaps(&source)
                .iter()
                .any(|gap| gap.enclosing_scope.as_deref() == Some(expected)
                    && !gap.affects_file_scope)
        );
    }
    let generic = rel(&root, "src/App/NamespaceGaps.cs");
    let scope = "Demo.Packing.Label<1>.Run";
    let call = sites_in_caller(&graph, &generic, scope)[0];
    assert_eq!(
        graph
            .relevant_native_syntax_gaps(&generic, Some(scope), call.offset as usize)
            .len(),
        1
    );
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
fn syntax_recovery_distinguishes_generic_and_numbered_overloads() {
    let root = fixture_dir("dotnet");
    let file = rel(&root, "src/App/OverloadGaps.cs");
    let graph = build_native_graph(&root, native_plan());
    for (broken, healthy) in [
        (".ctor(int)", ".ctor(string)"),
        ("Map<1>", "Map<2>"),
        // Passing by reference changes the overload but leaves the type text identical.
        ("Update(int)#2", "Update(int)"),
    ] {
        for method in [broken, healthy] {
            let scope = format!("Demo.App.Api.{method}");
            let mark = sites_in_caller(&graph, &file, &scope)
                .into_iter()
                .find(|site| site.source_callee == std::sync::Arc::from("Mark"))
                .unwrap_or_else(|| panic!("missing Mark call in {scope}"));
            let offset = mark.offset as usize;
            let gaps = graph.relevant_native_syntax_gaps(&file, Some(&scope), offset);
            if method == healthy {
                assert!(gaps.is_empty(), "{scope}: {gaps:?}");
                continue;
            }
            assert!(
                gaps.iter().any(|gap| {
                    gap.enclosing_scope.as_deref() == Some(scope.as_str())
                        && !gap.affects_file_scope
                        && !(gap.start_byte..=gap.end_byte).contains(&offset)
                }),
                "{scope}: {gaps:?}"
            );
        }
    }
}

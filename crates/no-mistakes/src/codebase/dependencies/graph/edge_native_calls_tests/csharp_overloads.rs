use super::super::ResolvedCallTarget;
use super::csharp_dispatch::native_plan;
use super::{build_native_graph, fixture_dir, rel, sites_in_caller};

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
            } if target.as_ref() == file.as_path() => scope.as_ref(),
            ResolvedCallTarget::ModuleExport {
                specifier,
                export_path,
                repository_target: None,
                ..
            } if specifier.as_ref() == "System.Reflection" => export_path.as_ref(),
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
            matches!(&site.target,ResolvedCallTarget::ModuleExport {repository_target: Some(repo_target), ..}
            if repo_target.0.as_ref() == rel(&root, "Parcel/Delivery.cs").as_path() && repo_target.1.as_ref() == expected),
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
            ResolvedCallTarget::RepositoryFunction { scope, .. } => scope.as_ref(),
            ResolvedCallTarget::ModuleExport {
                specifier,
                export_path,
                repository_target: None,
                ..
            } if specifier.as_ref() == "System" => export_path.as_ref(),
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
            "String.Trim",
            "Byte.ToString",
            "SByte.ToString",
            "Int16.ToString",
            "UInt16.ToString",
            "UInt32.ToString",
            "Int64.ToString",
            "UInt64.ToString",
            "Char.ToString",
            "Single.ToString",
            "Double.ToString",
            "Decimal.ToString",
            "Object.ToString",
            "IntPtr.ToString",
            "UIntPtr.ToString",
            "Outbox.Scale.Set(long,int)",
            "Outbox.Scale.Set(int,int)",
        ]
    );
}

#[test]
fn base_calls_respect_interface_and_assembly_boundaries_and_generic_owners() {
    let root = fixture_dir("dispatch");
    let file = rel(&root, "Outbox/Boundaries.cs");
    let graph = build_native_graph(&root, native_plan());
    let targets: Vec<_> = graph
        .call_sites_in_file(&file)
        .iter()
        .map(|site| match &site.target {
            _ if graph.native_unknown_reason(site).is_some()
                != matches!(site.target, ResolvedCallTarget::Unknown) =>
            {
                "misplaced diagnostic"
            }
            ResolvedCallTarget::RepositoryFunction { scope, .. } => scope.as_ref(),
            ResolvedCallTarget::ModuleExport {
                repository_target: Some(repo_target),
                ..
            } if repo_target.1.as_ref() == "Parcel.Freight.Unload" => repo_target.1.as_ref(),
            ResolvedCallTarget::ModuleExport {
                specifier,
                export_path,
                repository_target: None,
                ..
            } if specifier.as_ref() == "System" => export_path.as_ref(),
            ResolvedCallTarget::Unknown => "?",
            _ => "external",
        })
        .collect();
    assert_eq!(
        targets,
        [
            "?",
            "?",
            "Parcel.Freight.Unload",
            "Outbox.Bin.Put",
            "Outbox.Bin<1>.Put",
            "Outbox.IReceipt.Print(long)",
            "Random.Next",
            "Outbox.Batch..ctor",
            "Outbox.Trace.Record",
            "Outbox.Badge.Draw",
            "Outbox.Trace.Make",
            "?",
        ]
    );
}

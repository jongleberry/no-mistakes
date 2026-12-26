use super::super::{GraphBuildPlan, ResolvedCallTarget};
use super::{build_native_graph, fixture_dir, rel, sites_in_caller};

#[test]
fn swift_dispatch() {
    let root = fixture_dir("swift-dispatch");
    let graph = build_native_graph(
        &root,
        GraphBuildPlan {
            native_calls: true,
            ..Default::default()
        },
    );
    let targets = |file: &str, caller: &str| {
        sites_in_caller(&graph, &rel(&root, file), caller)
            .into_iter()
            .map(|site| match &site.target {
                ResolvedCallTarget::RepositoryFunction { file, scope }
                | ResolvedCallTarget::ModuleExport {
                    repository_target: Some((file, scope)),
                    ..
                } => format!(
                    "{}#{scope}",
                    no_mistakes_invocation::RepoPath::slash_os_display(
                        file.strip_prefix(&root).unwrap()
                    )
                ),
                _ => format!("{:?}", site.target),
            })
            .collect::<Vec<_>>()
    };
    let send = "Sources/Inbox/Send.swift";
    let results = [
        targets(send, "run"),
        targets("Sources/Inbox/Desk.swift", "Desk.flush"),
        targets("Sources/Post/Mailer.swift", "Mailer.check"),
        targets(send, "dynamic"),
        targets(send, "unavailable"),
    ];
    let missing = graph.parse_error(&rel(&root, "Absent/Package.swift"));
    println!("{results:#?}\nAbsent/Package.swift = {missing:?}");
    assert_eq!(
        results[0],
        [
            "Sources/Post/Mailer.swift#Mailer.send(to:)",
            "Sources/Post/Mailer.swift#Mailer.send(id:)",
            "Sources/Post/Mailer.swift#Queue.send",
            "Sources/Extras/Delivery.swift#Mailer.deliver(retries:done:)",
            "Sources/Post/Mailer.swift#Mailer.init(id:)",
            "Sources/Post/Mailer.swift#Mailer.send(to:)",
            "Sources/Post/Mailer.swift#Mailer.ready",
            "Sources/Inbox/Send.swift#emit",
            "Sources/Inbox/Send.swift#emit",
            "Sources/Inbox/Send.swift#finish",
            "Sources/Inbox/Send.swift#Factory.make",
            "Unknown",
            "Sources/Inbox/Send.swift#complete",
            "Sources/Inbox/Send.swift#Item",
            "Sources/Inbox/Send.swift#Item.init",
            "Sources/Inbox/Send.swift#notify",
            "Sources/Inbox/Send.swift#Worker.send()#static",
            "Sources/Inbox/Send.swift#Worker",
            "Sources/Inbox/Send.swift#Worker.send()",
            "Sources/Inbox/Send.swift#record(_:)#2",
            "Sources/Inbox/Send.swift#Worker.forward",
            "Sources/Inbox/Send.swift#Worker.relay",
            "Sources/Inbox/Send.swift#LocalWorker",
            "Sources/Inbox/Send.swift#LocalWorker.forward",
        ]
    );
    assert_eq!(
        results[1],
        [
            "Sources/Post/Mailer.swift#Mailer.send(to:)",
            "Sources/Post/Mailer.swift#Mailer.send(id:)"
        ]
    );
    assert_eq!(results[2], ["Sources/Post/Mailer.swift#Mailer.ready"]);
    assert_eq!(results[3], ["Unknown"; 3]);
    assert_eq!(results[4], ["Unknown"; 2]);
    assert_eq!(
        missing,
        Some("configured Swift package has no usable Package.swift")
    );
    for site in sites_in_caller(&graph, &rel(&root, send), "dynamic") {
        assert!(site.swift_unknown_reason().is_some());
        assert!(site.target_node.is_none());
    }
    assert_eq!(
        targets(send, "overloads"),
        [
            "Sources/Post/Mailer.swift#Mailer.init(to:)",
            "Sources/Extras/Delivery.swift#Mailer.deliver(retries:done:)",
            "Sources/Extras/Delivery.swift#Mailer.deliver(id:)",
            "Unknown"
        ]
    );
    assert_eq!(
        targets(send, "Outbox.check"),
        ["Sources/Inbox/Send.swift#Outbox.send"]
    );
    assert_eq!(
        targets(send, "Worker.send()#static"),
        ["Sources/Inbox/Send.swift#safe"]
    );
    assert_eq!(
        targets(send, "Worker.send()"),
        ["Sources/Inbox/Send.swift#risky"]
    );
    assert_eq!(
        targets("Sources/Extras/Delivery.swift", "Mailer.forward"),
        ["Sources/Post/Mailer.swift#Queue.send"]
    );
    assert_eq!(
        targets("Sources/Extras/Delivery.swift", "sendFromExtras"),
        [
            "Sources/Extras/Delivery.swift#Mailer.deliver(id:)",
            "Sources/Post/Mailer.swift#Mailer.send(to:)"
        ]
    );
    assert_eq!(
        targets(send, "record(_:)#2"),
        ["Sources/Inbox/Send.swift#safe"]
    );
    assert_eq!(
        targets(send, "record(_:)"),
        ["Sources/Inbox/Send.swift#risky"]
    );
    assert_eq!(
        targets(send, "Worker.forward"),
        ["Sources/Inbox/Send.swift#Worker.perform"]
    );
    let private_calls = targets(send, "LocalWorker.execute");
    let vendor = rel(&root, "VendorCase/Sources/Consumer/Consumer.swift");
    let calls = sites_in_caller(&graph, &vendor, "invoke");
    println!(
        "Private helpers = {private_calls:?}\nPrebuilt = {:?}",
        calls[0].target
    );
    assert_eq!(
        private_calls,
        ["Sources/Inbox/Send.swift#LocalWorker.process", "Unknown"]
    );
    assert!(
        matches!(&calls[0].target, ResolvedCallTarget::ModuleExport {specifier,export_path,repository_target:None,..} if specifier=="Prebuilt" && export_path=="Client.send")
    );
    assert!(calls[0].target_node.is_none());
    assert_eq!(
        targets(send, "LocalWorker.forward"),
        ["Sources/Inbox/Send.swift#LocalWorker.submit"]
    );
    assert_eq!(
        targets(send, "Worker.relay"),
        ["Sources/Inbox/Send.swift#Worker.perform"]
    );
    let external = targets(send, "checkExtensions");
    let forwarding = targets(send, "Sending.forward");
    println!("Extension calls = {external:?}, forwarding = {forwarding:?}");
    let preview = "Sources/Inbox/Send.swift#Sending.preview";
    assert_eq!(
        external,
        ["Sources/Inbox/Send.swift#String.projectHelper", preview]
    );
    assert_eq!(forwarding, [preview, "Unknown"]);
    let default_graph = build_native_graph(&root, GraphBuildPlan::default());
    assert!(default_graph
        .call_sites_in_file(&rel(&root, send))
        .is_empty());
    assert!(default_graph
        .parse_error(&rel(&root, "Absent/Package.swift"))
        .is_none());
}

#[test]
fn swift_review() {
    let root = fixture_dir("swift-dispatch");
    let graph = build_native_graph(
        &root,
        GraphBuildPlan {
            native_calls: true,
            ..Default::default()
        },
    );
    let file = rel(&root, "Sources/Inbox/Review.swift");
    let actual: Vec<_> = ["Worker.schedule", "Worker.start", "review"]
        .into_iter()
        .flat_map(|caller| sites_in_caller(&graph, &file, caller))
        .map(|site| match &site.target {
            ResolvedCallTarget::RepositoryFunction { scope, .. }
            | ResolvedCallTarget::ModuleExport {
                repository_target: Some((_, scope)),
                ..
            } => scope.as_str(),
            _ => "Unknown",
        })
        .collect();
    println!("Review targets = {actual:?}");
    assert_eq!(
        actual,
        [
            "Worker.send()#static",
            "Worker.send()",
            "String.projectHelper",
            "receive",
            "export"
        ]
    );
}

#[test]
fn swift_shared_file() {
    use crate::codebase::{analysis_session::PathInterner, swift, ts_source};
    let root = fixture_dir("swift-dispatch");
    let file = rel(&root, "Sources/Inbox/Review.swift");
    let mut facts = swift::collect_swift_facts_with_options(
        &root,
        &ts_source::discover_visible_paths(&root),
        &[".".into()],
        None,
        &Default::default(),
        None,
        true,
    );
    // Model a shared Xcode source in a second target without the Post dependency.
    facts.packages[0]
        .targets
        .get_mut("Mirror")
        .unwrap()
        .members
        .push(file.clone());
    let output = swift::resolve_swift_invocations(
        &facts,
        super::super::CallTraversal::Transitive,
        &PathInterner::new(),
    );
    let calls: Vec<_> = output
        .call_sites
        .iter()
        .filter(|s| s.file == file && s.caller.as_deref() == Some("sharedSource"))
        .map(|s| s.target_node.is_some())
        .collect();
    println!("Shared source edges = {calls:?}");
    assert_eq!(calls, [false, true]);
}

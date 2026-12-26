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
    let default_graph = build_native_graph(&root, GraphBuildPlan::default());
    assert!(default_graph
        .call_sites_in_file(&rel(&root, send))
        .is_empty());
    assert!(default_graph
        .parse_error(&rel(&root, "Absent/Package.swift"))
        .is_none());
}

use super::super::{GraphBuildPlan, ResolvedCallTarget};
use super::{build_native_graph, fixture_dir, rel, sites_in_caller};

#[test]
fn swift_targets() {
    let root = fixture_dir("swift-targets");
    let graph = build_native_graph(
        &root,
        GraphBuildPlan {
            native_calls: true,
            ..Default::default()
        },
    );
    let file = rel(&root, "Sources/Atlas/Draw.swift");
    let actual: Vec<_> = [
        "mural",
        "border",
        "render",
        "hidden",
        "Easel.sketch",
        "Easel.trace",
    ]
    .into_iter()
    .flat_map(|caller| sites_in_caller(&graph, &file, caller))
    .map(|site| match &site.target {
        ResolvedCallTarget::RepositoryFunction { file, scope } => {
            format!("{}#{scope}", file.file_name().unwrap().to_str().unwrap())
        }
        ResolvedCallTarget::ModuleExport {
            repository_target: Some(repo_target),
            ..
        } => format!("{}#{}", repo_target.0.file_name().unwrap().to_str().unwrap(), repo_target.1),
        ResolvedCallTarget::Unknown => "Unknown".to_owned(),
        other => panic!("{other:?}"),
    })
    .collect();
    println!("{actual:?}");
    assert_eq!(
        actual,
        [
            "Unknown",
            "Unknown",
            "Gloss.swift#String.gloss",
            "Unknown",
            "Draw.swift#dry",
            "Draw.swift#rinse",
            "Draw.swift#mix",
            "Unknown",
            "Draw.swift#Easel.draw()",
            "Draw.swift#Easel.draw()#static"
        ]
    );
}

#[test]
fn conflicting_owners() {
    let root = fixture_dir("swift-owners");
    let graph = build_native_graph(
        &root,
        GraphBuildPlan {
            native_calls: true,
            ..Default::default()
        },
    );
    for path in ["Common/Canvas.swift", "Print/Common/Canvas.swift"] {
        let file = rel(&root, path);
        let calls = sites_in_caller(&graph, &file, "display");
        println!("{path} shared calls = {}", calls.len());
        assert_eq!(calls.len(), 2);
        assert_eq!(calls[0].target, ResolvedCallTarget::Unknown);
        assert!(super::has_call_edge(
            &graph, &file, "display", &file, "prepare"
        ));
    }
}

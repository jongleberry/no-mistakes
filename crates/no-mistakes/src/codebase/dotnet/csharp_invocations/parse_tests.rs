use super::extract_csharp_invocations;
use super::types::CSharpCallKind;

fn invocations(source: &str) -> Vec<super::types::CSharpInvocation> {
    let (tree, _) = super::super::csharp_declarations::parse_csharp_tree(source);
    extract_csharp_invocations(&tree, source).invocations
}

#[test]
fn conditional_access_chains_keep_the_outer_call_site_shape() {
    let source = "class C {\n  void M(Service? service) {\n    service?.Send();\n    service?.Pipeline.Deliver();\n    service?.First()?.Second();\n    service?.Pipeline?.Deliver();\n  }\n}\n";
    let invocations = invocations(source);
    assert_eq!(invocations.len(), 5);
    let send = &invocations[0];
    assert_eq!(send.start_byte, source.find("service?.Send").unwrap());
    assert_eq!(send.source_callee, "service?.Send");
    assert_eq!(
        send.kind,
        CSharpCallKind::Member {
            receiver_chain: vec!["service".into()],
            receiver_created_type: None,
            is_this: false,
            member: "Send".into(),
        }
    );
    let deliver = &invocations[1];
    assert_eq!(
        deliver.start_byte,
        source.find("service?.Pipeline").unwrap()
    );
    assert_eq!(deliver.source_callee, "service?.Pipeline.Deliver");
    assert_eq!(
        deliver.kind,
        CSharpCallKind::Member {
            receiver_chain: vec!["service".into(), "Pipeline".into()],
            receiver_created_type: None,
            is_this: false,
            member: "Deliver".into(),
        }
    );
    let first = &invocations[2];
    assert_eq!(first.start_byte, source.find("service?.First").unwrap());
    assert_eq!(first.source_callee, "service?.First");
    assert_eq!(
        first.kind,
        CSharpCallKind::Member {
            receiver_chain: vec!["service".into()],
            receiver_created_type: None,
            is_this: false,
            member: "First".into(),
        }
    );
    let second = &invocations[3];
    assert_eq!(second.start_byte, source.find("service?.First").unwrap());
    assert_eq!(second.source_callee, "service?.First()?.Second");
    assert_eq!(second.kind, CSharpCallKind::Unknown);
    let nested = &invocations[4];
    assert_eq!(
        nested.start_byte,
        source.find("service?.Pipeline?.Deliver").unwrap()
    );
    assert_eq!(nested.source_callee, "service?.Pipeline?.Deliver");
    assert_eq!(
        nested.kind,
        CSharpCallKind::Member {
            receiver_chain: vec!["service".into(), "Pipeline".into()],
            receiver_created_type: None,
            is_this: false,
            member: "Deliver".into(),
        }
    );
}

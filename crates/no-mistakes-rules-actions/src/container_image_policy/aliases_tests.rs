use super::*;
use tests::*;
#[test]
fn yaml_images_stops_on_limit_resets_next_root_and_budgets_aliased_services() {
    use crate::yaml_document::Document;
    use crate::yaml_images::{visit_images_from_root, ImageTraversal, ImageVisit, YamlImageEvent};

    let multi_root = concat!(
        "jobs:\n",
        "  first:\n",
        "    services:\n",
        "      a:\n",
        "        image: evil.io/a:1\n",
        "      b:\n",
        "        image: evil.io/b:1\n",
        "  second:\n",
        "    container: evil.io/c:1\n",
        "---\n",
        "jobs:\n",
        "  next_doc:\n",
        "    container: evil.io/d:1\n",
    );
    let (doc, _) = Document::parse_with_comments(multi_root);
    let mut seen = Vec::new();
    let mut limited_roots = Vec::new();
    visit_images_from_root(
        &doc,
        0,
        ImageTraversal::ContainerPolicy { action: false },
        |ev| match ev {
            YamlImageEvent::Image(item) => {
                seen.push((item.root_index, item.image.unwrap().to_owned()));
                if item.root_index == 0 {
                    ImageVisit::Limited
                } else {
                    ImageVisit::Continue
                }
            }
            YamlImageEvent::Limited { root_line } => {
                limited_roots.push(root_line);
                ImageVisit::Continue
            }
        },
    );
    assert_eq!(
        seen,
        vec![(0, "evil.io/a:1".to_owned()), (1, "evil.io/d:1".to_owned()),],
        "expected stop after first image in root 0 and reset for root 1"
    );
    assert_eq!(limited_roots.len(), 1);

    let wide_fields = (0..400).map(|i| format!("  k{i}: v\n")).collect::<String>();
    let aliased_svcs = format!(
        "x-svcs: &svcs\n{}jobs:\n{}",
        (0..250)
            .map(|i| format!("  s{i}:\n    image: ghcr.io/acme/s:1@sha256:{DIGEST}\n"))
            .collect::<String>(),
        (0..500)
            .map(|j| format!("  j{j}:\n    services: *svcs\n"))
            .collect::<String>(),
    );
    for (name, yaml) in [
        ("services", aliased_svcs),
        (
            "wide-job",
            format!(
                "x-w: &w\n{wide_fields}jobs:\n{}",
                (0..400)
                    .map(|j| format!("  j{j}: *w\n"))
                    .collect::<String>()
            ),
        ),
        (
            "wide-container",
            format!(
                "x-w: &w\n{wide_fields}jobs:\n{}",
                (0..400)
                    .map(|j| format!("  j{j}:\n    container: *w\n"))
                    .collect::<String>()
            ),
        ),
        (
            "wide-service",
            format!(
                "x-w: &w\n{wide_fields}jobs:\n{}",
                (0..400)
                    .map(|j| format!("  j{j}:\n    services:\n      s: *w\n"))
                    .collect::<String>()
            ),
        ),
    ] {
        let (doc, _) = Document::parse_with_comments(&yaml);
        let mut limited = false;
        visit_images_from_root(
            &doc,
            0,
            ImageTraversal::ContainerPolicy { action: false },
            |ev| {
                limited |= matches!(ev, YamlImageEvent::Limited { .. });
                ImageVisit::Continue
            },
        );
        assert!(limited, "{name} alias expansion must hit traversal budget");
    }
}

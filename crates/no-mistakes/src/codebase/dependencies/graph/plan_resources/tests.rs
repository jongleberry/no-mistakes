use super::*;
use crate::codebase::ts_resources::ResourceDiagnosticKind::DynamicPath;

#[test]
fn plan_resource_lookup_visits_only_local_and_global_diagnostics() {
    let diagnostic = |file: &str, kind, line| ResourceGraphDiagnostic {
        consumer: file.into(),
        kind,
        line,
        module_closure: false,
    };
    let mut records = vec![
        diagnostic("a", UnreadableHtmlBundle, 1),
        diagnostic("b", DynamicPath, 2),
        diagnostic("b", UnreadableHtmlBundle, 3),
        diagnostic("c", UnreadableHtmlBundle, 4),
    ];
    records.extend((5..105).map(|line| diagnostic("other", DynamicPath, line)));
    records.sort();
    let index = DiagnosticIndex::build(&records);
    let mut visits = 0;
    for file in ["b", "missing", "b"] {
        let actual: Vec<_> = index
            .matching(Path::new(file), |i| {
                visits += 1;
                &records[i]
            })
            .collect();
        let expected: Vec<_> = records
            .iter()
            .filter(|d| d.consumer == Path::new(file) || d.kind == UnreadableHtmlBundle)
            .collect();
        assert_eq!(actual, expected);
    }
    assert_eq!(visits, 11);
}

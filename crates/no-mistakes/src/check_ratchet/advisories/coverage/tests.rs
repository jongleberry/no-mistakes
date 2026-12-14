use super::{csharp, declarations, python, swift};
use std::path::Path;

#[test]
fn stable_declaration_name_normalizes_enclosing_anonymous_ordinals_and_strips_body_hashes() {
    assert_eq!(
        declarations::stable_declaration_name("first").as_deref(),
        Some("first")
    );
    assert_eq!(
        declarations::stable_declaration_name("Service::load").as_deref(),
        Some("Service::load")
    );
    assert_eq!(
        declarations::stable_declaration_name("first#0123456789abcdef").as_deref(),
        Some("first")
    );
    assert_eq!(
        declarations::stable_declaration_name("first#0123456789abcdef#").as_deref(),
        Some("first")
    );
    assert_eq!(declarations::stable_declaration_name(""), None);
    assert_eq!(
        declarations::stable_declaration_name("first::arrow#1"),
        None
    );
    assert_eq!(declarations::stable_declaration_name("anon#2"), None);
    assert_eq!(declarations::stable_declaration_name("class#1"), None);
    assert_eq!(
        declarations::stable_declaration_name("outer::closure#1"),
        None
    );
    assert_eq!(
        declarations::stable_declaration_name("class#1::load").as_deref(),
        Some("<class>::load")
    );
    assert_eq!(
        declarations::stable_declaration_name("outer::closure#1::first").as_deref(),
        Some("outer::<closure>::first")
    );
    assert_eq!(
        declarations::stable_declaration_name("outer::closure#2::first").as_deref(),
        Some("outer::<closure>::first")
    );
    assert_eq!(
        declarations::stable_declaration_name("outer::closure#1::closure#2::helper").as_deref(),
        Some("outer::<closure>::<closure>::helper")
    );
    assert_eq!(
        declarations::stable_declaration_name("outer::arrow#1::inner").as_deref(),
        Some("outer::<arrow>::inner")
    );
    assert_eq!(
        declarations::stable_declaration_name("outer::anon#1::inner").as_deref(),
        Some("outer::<anon>::inner")
    );
    assert_eq!(
        declarations::stable_declaration_name("keep#not_a_hash").as_deref(),
        Some("keep#not_a_hash")
    );
}

#[test]
fn select_enclosing_prefers_innermost_named_declaration() {
    let spans = vec![
        declarations::DeclarationSpan {
            name: "outer".into(),
            start_line: 1,
            end_line: 12,
        },
        declarations::DeclarationSpan {
            name: "outer::inner".into(),
            start_line: 4,
            end_line: 8,
        },
    ];
    assert_eq!(declarations::select_enclosing(&spans, 2), Some("outer"));
    assert_eq!(
        declarations::select_enclosing(&spans, 6),
        Some("outer::inner")
    );
    assert_eq!(declarations::select_enclosing(&spans, 15), None);
}

#[test]
fn csharp_collects_scoped_methods_overloads_properties_and_local_functions() {
    let source = r#"namespace App.Core;

public class Service {
    public string? First() {
        return null;
    }

    public string? Second() {
        string? Local() {
            return null;
        }
        return Local();
    }

    public string? Parse(int id) {
        return null;
    }

    public string? Parse(string name) {
        return null;
    }

    public string? Value {
        get { return null; }
        set { _ = value; }
    }
}
"#;
    let spans = csharp::collect(source).unwrap();
    assert_eq!(
        declarations::select_enclosing(&spans, 5),
        Some("App.Core::Service::First()")
    );
    assert_eq!(
        declarations::select_enclosing(&spans, 10),
        Some("App.Core::Service::Second()::Local()")
    );
    assert_eq!(
        declarations::select_enclosing(&spans, 12),
        Some("App.Core::Service::Second()")
    );
    assert_eq!(
        declarations::select_enclosing(&spans, 16),
        Some("App.Core::Service::Parse(int)")
    );
    assert_eq!(
        declarations::select_enclosing(&spans, 20),
        Some("App.Core::Service::Parse(string)")
    );
    assert_eq!(
        declarations::select_enclosing(&spans, 24),
        Some("App.Core::Service::Value::get")
    );

    let extra = r#"namespace Legacy {
    public struct Pair {
        public Pair(int value) { _ = value; }
        public int this[int i] { get { return i; } }
        public static Pair operator +(Pair a, Pair b) { return a; }
    }

    public class Resource {
        ~Resource() { }
    }
}
"#;
    let extra_spans = csharp::collect(extra).unwrap();
    assert_eq!(
        declarations::select_enclosing(&extra_spans, 3),
        Some("Legacy::Pair::Pair(int)")
    );
    assert_eq!(
        declarations::select_enclosing(&extra_spans, 4),
        Some("Legacy::Pair::this[int]::get")
    );
    assert_eq!(
        declarations::select_enclosing(&extra_spans, 5),
        Some("Legacy::Pair::operator +(Pair,Pair)")
    );
    assert_eq!(
        declarations::select_enclosing(&extra_spans, 9),
        Some("Legacy::Resource::~Resource")
    );
    assert!(csharp::collect("public class Broken {").is_err());
}

#[test]
fn swift_collects_scoped_functions_overloads_initializers_and_computed_properties() {
    let source = r#"class Service {
    func first() -> String? {
        return nil
    }

    func second() -> String? {
        return nil
    }

    func load(id: Int) -> String? {
        return nil
    }

    func load(_ name: String) -> String? {
        return nil
    }

    init(value: Int) {
        _ = value
    }

    deinit {
        _ = 0
    }

    var current: String? {
        get {
            return nil
        }
        set {
            _ = newValue
        }
    }

    var watched: Int = 0 {
        willSet { _ = newValue }
        didSet { _ = oldValue }
    }

    subscript(index: Int) -> Int {
        return index
    }
}
"#;
    let spans = swift::collect(source).unwrap();
    assert_eq!(
        declarations::select_enclosing(&spans, 3),
        Some("Service::first()")
    );
    assert_eq!(
        declarations::select_enclosing(&spans, 7),
        Some("Service::second()")
    );
    assert_eq!(
        declarations::select_enclosing(&spans, 11),
        Some("Service::load(id:Int)")
    );
    assert_eq!(
        declarations::select_enclosing(&spans, 15),
        Some("Service::load(_:String)")
    );
    assert_eq!(
        declarations::select_enclosing(&spans, 19),
        Some("Service::init(value:Int)")
    );
    assert_eq!(
        declarations::select_enclosing(&spans, 23),
        Some("Service::deinit")
    );
    assert_eq!(
        declarations::select_enclosing(&spans, 28),
        Some("Service::current::get")
    );
    assert_eq!(
        declarations::select_enclosing(&spans, 31),
        Some("Service::current::set")
    );
    assert_eq!(
        declarations::select_enclosing(&spans, 36),
        Some("Service::watched::willSet")
    );
    assert_eq!(
        declarations::select_enclosing(&spans, 37),
        Some("Service::watched::didSet")
    );
    assert_eq!(
        declarations::select_enclosing(&spans, 41),
        Some("Service::subscript(index:Int)")
    );
    assert!(swift::collect("struct Broken {").is_err());
}

#[test]
fn python_collects_scoped_functions_methods_and_nested_defs() {
    let source = r#"class Service:
    def first(self):
        return None

    def second(self):
        def helper():
            return None
        return helper()

def top_level():
    if True:
        def branch_fn():
            return None
        return branch_fn()
    return None
"#;
    let spans = python::collect(source).unwrap();
    assert_eq!(
        declarations::select_enclosing(&spans, 3),
        Some("Service::first")
    );
    assert_eq!(
        declarations::select_enclosing(&spans, 7),
        Some("Service::second::helper")
    );
    assert_eq!(
        declarations::select_enclosing(&spans, 8),
        Some("Service::second")
    );
    assert!(declarations::select_enclosing(&spans, 13)
        .is_some_and(|name| name.starts_with("top_level::branch_fn@if(")));
    assert_eq!(
        declarations::select_enclosing(&spans, 15),
        Some("top_level")
    );
    assert!(python::collect("def broken(:").is_err());
}

#[test]
fn rust_complexity_report_preserves_declaration_spans_with_opaque_macros() {
    let source = r#"pub fn first(value: &str, flag: bool) -> Option<&'static str> {
    tracing::info!(value = %value);
    if flag {
        return None;
    }
    Some("first")
}

pub fn second(value: &str, flag: bool) -> Option<&'static str> {
    tracing::info!(value = %value);
    if flag {
        return None;
    }
    Some("second")
}
"#;
    let report = no_mistakes_metrics::collect_rust_complexity_report(source, "src/service.rs")
        .expect("valid Rust file with opaque macros must parse");
    assert!(
        report.functions.is_empty(),
        "opaque macros omit complexity scores"
    );
    let spans: Vec<declarations::DeclarationSpan> = report
        .declarations
        .iter()
        .map(|decl| declarations::DeclarationSpan {
            name: decl.name.clone(),
            start_line: decl.start_line as usize,
            end_line: decl.end_line as usize,
        })
        .collect();
    assert_eq!(declarations::select_enclosing(&spans, 4), Some("first"));
    assert_eq!(declarations::select_enclosing(&spans, 12), Some("second"));
    assert_eq!(report.opaque_macro_spans, vec![(2, 2), (10, 10)]);
}

#[test]
fn rust_complexity_report_tracks_multiline_opaque_macro_spans_and_closure_nested_fns() {
    let source = r#"pub fn outer(flag: bool) -> Option<&'static str> {
    let f = || {
        fn first(flag: bool) -> Option<&'static str> {
            if flag {
                return None;
            }
            Some("first")
        }
        first(flag)
    };
    define_helpers! {
        fn hidden(flag: bool) -> Option<&'static str> {
            if flag {
                return None;
            }
            Some("hidden")
        }
    }
    f()
}
"#;
    let report = no_mistakes_metrics::collect_rust_complexity_report(source, "src/service.rs")
        .expect("valid Rust file must parse");
    assert_eq!(report.opaque_macro_spans, vec![(11, 18)]);
    let decls = declarations::from_rust_report(&report);
    assert_eq!(
        declarations::select_enclosing(&decls.spans, 5),
        Some("outer::<closure>::first")
    );
    assert!(!decls.in_opaque_span(5));
    assert!(decls.in_opaque_span(14));

    let mut with_anon = report;
    with_anon
        .declarations
        .push(no_mistakes_metrics::DeclarationSpan {
            name: "outer::closure#1".into(),
            start_line: 2,
            end_line: 10,
        });
    assert_eq!(declarations::from_rust_report(&with_anon), decls);
}

#[test]
fn rust_report_marks_same_named_functions_in_sibling_closures_ambiguous() {
    let source = r#"pub fn outer(flag: bool) -> (Option<&'static str>, Option<&'static str>) {
    let make_first = || {
        fn shared(flag: bool) -> Option<&'static str> {
            if flag {
                return None;
            }
            Some("first")
        }
        shared(flag)
    };
    let make_second = || {
        fn shared(flag: bool) -> Option<&'static str> {
            if flag {
                return None;
            }
            Some("second")
        }
        shared(flag)
    };
    (make_first(), make_second())
}
"#;
    let report = no_mistakes_metrics::collect_rust_complexity_report(source, "src/service.rs")
        .expect("valid Rust file must parse");
    let decls = declarations::from_rust_report(&report);
    assert_eq!(
        declarations::select_enclosing(&decls.spans, 5),
        Some("outer::<closure>::shared")
    );
    assert!(decls.is_ambiguous_name("outer::<closure>::shared"));
    assert!(!decls.is_ambiguous_name("outer"));
}

#[test]
fn rust_sites_report_same_named_functions_in_sibling_closures_incomplete() {
    let root = crate::test_support::rule_fixture_root("coverage-patch")
        .join("advisory-declarations/rust-sibling-closure-same-name/swap")
        .canonicalize()
        .unwrap();
    let path = root.join("src/service.rs");
    let sources = crate::codebase::rules::source_store_for_files(&[path]);
    let finding = crate::codebase::rules::RuleFinding {
        rule: crate::codebase::rules::COVERAGE_PATCH.into(),
        file: "src/service.rs".into(),
        line: 14,
        message: "uncovered changed line".into(),
        import: None,
        target: Some("uncovered-lines".into()),
        causes: Vec::new(),
        uncovered_lines: vec![14],
    };

    let (sites, failures) = super::sites(&root, &sources, &Default::default(), &[finding]);

    assert!(sites.is_empty());
    assert_eq!(failures.len(), 1);
    assert_eq!(
        failures[0].message,
        "cannot distinguish same-named Rust declaration scopes"
    );
    assert_eq!(
        failures[0].file.as_deref(),
        Some(Path::new("src/service.rs"))
    );
}

#[test]
fn rust_sites_keep_unique_inner_functions_under_same_named_parent_closures() {
    let root = crate::test_support::rule_fixture_root("coverage-patch")
        .join("advisory-declarations/rust-sibling-closure-unique-inner")
        .canonicalize()
        .unwrap();
    let path = root.join("src/service.rs");
    let sources = crate::codebase::rules::source_store_for_files(&[path]);
    let finding = crate::codebase::rules::RuleFinding {
        rule: crate::codebase::rules::COVERAGE_PATCH.into(),
        file: "src/service.rs".into(),
        line: 8,
        message: "uncovered changed line".into(),
        import: None,
        target: Some("uncovered-lines".into()),
        causes: Vec::new(),
        uncovered_lines: vec![8],
    };

    let (sites, failures) = super::sites(&root, &sources, &Default::default(), &[finding]);

    assert!(failures.is_empty());
    assert_eq!(sites.len(), 1);
    assert_eq!(
        sites[0].fingerprint,
        crate::check_ratchet::fingerprint([
            "line",
            "if flag {",
            "uncovered-lines",
            "",
            "decl",
            "outer::<closure>::shared::validate",
        ])
    );
}

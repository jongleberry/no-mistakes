use super::{parse, read, DartDirectives, DartLink};

fn directives(source: &str) -> DartDirectives {
    read(&parse(source), source)
}

fn uris(source: &str) -> Vec<(DartLink, String)> {
    let found = directives(source);
    assert!(found.unreadable.is_empty(), "{source}: {found:?}");
    found
        .uris
        .into_iter()
        .map(|uri| (uri.link, uri.uri))
        .collect()
}

#[test]
fn every_kind_of_directive_is_read() {
    let source = "#!/usr/bin/env dart\n// import 'comment.dart';\n@Deprecated('x')\nlibrary a.b;\nimport r'raw.dart' as r;\nimport 'package:a/' 'b.dart' deferred as b;\nexport \"out.dart\" show Out;\npart 'one.dart';\nvoid main() => print(\"import 'text.dart';\");\n";
    let expected = [
        (DartLink::Import, "raw.dart"),
        (DartLink::Import, "package:a/b.dart"),
        (DartLink::Export, "out.dart"),
        (DartLink::Part, "one.dart"),
    ];
    assert_eq!(
        uris(source),
        expected.map(|(link, uri)| (link, uri.to_string()))
    );
}

#[test]
fn nothing_that_can_stand_above_a_directive_hides_it() {
    for head in [
        "/// Doc.\n",
        "///\n",
        "/// ```dart\n/// import 'no.dart';\n/// /*\n/// ```\n",
        "/** Doc. */\n",
        "/** a /* b */ c */ ",
        "/**/",
        "/***********\n * Banner\n ***********/\n",
        "////////////\n// Banner\n////////////\n",
        "// Copyright 2026. It's a \"license\".\n\n",
        "/* outer /* inner */ */\n",
        "// @dart=2.19\n",
        "\u{feff}/// Doc.\r\n",
        "@A('x')\n",
        "/// Doc.\n@A(1, b: [C])\n/// Doc.\n@d.e\n",
    ] {
        let directives = ["import 'a.dart';", "export 'b.dart';", "part 'c.dart';"];
        let expected = [
            (DartLink::Import, "a.dart".to_string()),
            (DartLink::Export, "b.dart".to_string()),
            (DartLink::Part, "c.dart".to_string()),
        ];
        let source = directives.map(|line| format!("{head}{line}\n")).concat();
        assert_eq!(uris(&source), expected, "{source}");
        for library in ["library;", "library a.b;"] {
            let source = format!("{head}{library}\n{source}{head}class A {{}}\n");
            assert_eq!(uris(&source), expected, "{source}");
        }
        let part = format!("{head}part of 'a.dart';\n");
        assert_eq!(uris(&part), [(DartLink::PartOf, "a.dart".to_string())]);
    }
}

#[test]
fn a_function_can_have_the_name_of_a_directive() {
    for function in [
        "part() => 1;",
        "@A()\nimport(int a) => a;",
        "export<T>(T a) {}",
    ] {
        let source = format!("import 'a.dart';\n{function}\n");
        assert_eq!(uris(&source), [(DartLink::Import, "a.dart".to_string())]);
    }
}

#[test]
fn a_conditional_import_has_a_uri_for_each_platform() {
    let source =
        "import 'stub.dart' if (dart.library.io) 'io.dart' if (a.b == 'no.dart') 'web.dart';\n";
    let found: Vec<_> = uris(source).into_iter().map(|(_, uri)| uri).collect();
    assert_eq!(found, ["stub.dart", "io.dart", "web.dart"]);
}

#[test]
fn a_part_names_its_library_by_file_or_by_name() {
    assert_eq!(
        uris("part of 'a.dart';\n"),
        [(DartLink::PartOf, "a.dart".to_string())]
    );
    let named = directives("part of a.b;\nclass A {}\n");
    assert_eq!(named.part_of_name, Some((1, "a.b".to_string())));
    assert!(named.uris.is_empty() && named.unreadable.is_empty());
}

#[test]
fn a_directive_that_cannot_be_read_has_its_line() {
    let cases: [(&str, &[u32]); 12] = [
        ("import foo;\nclass A {}\n", &[1]),
        ("import 'a$x.dart';\nclass A {}\n", &[1]),
        ("import 'a\\u0062.dart';\nclass A {}\n", &[1]),
        ("import '';\n", &[1]),
        ("import 'a.dart';\nimport ;\nclass A {}\n", &[2]),
        ("import 'a.dart'\nclass A {}\n", &[1]),
        ("import 'a.dart\nimport 'b.dart';\nclass A {}\n", &[1]),
        ("library augment 'a.dart';\nclass A {}\n", &[1]),
        ("part of 'a.dart';\nimport 'b.dart';\nclass A {}\n", &[2]),
        ("/// Doc.\n@A()\nimport foo;\nclass A {}\n", &[2]),
        ("library\nimport 'a.dart';\nclass A {}\n", &[1]),
        ("import 'a.dart';\nlibrary a;\nclass A {}\n", &[2]),
    ];
    for (source, lines) in cases {
        assert_eq!(directives(source).unreadable, lines, "{source}");
    }
}

#[test]
fn directives_around_a_merge_conflict_are_kept() {
    let source = "import 'a.dart';\n<<<<<<< ours\nimport 'b.dart';\n=======\nimport 'c.dart';\n>>>>>>> theirs\nclass A {}\n";
    let found = directives(source);
    assert_eq!(found.uris[0].uri, "a.dart");
    assert!(found.unreadable.contains(&3), "{found:?}");
}

#[test]
fn an_error_below_the_directives_is_not_a_gap() {
    for source in [
        "import 'a.dart';\nclass A { void f( { }\n",
        "import 'a.dart';\nvoid main() { ??? }\nimport 'late.dart';\n",
        "import 'a.dart';\n??? class A {}\n",
    ] {
        assert_eq!(
            uris(source),
            [(DartLink::Import, "a.dart".to_string())],
            "{source}"
        );
    }
}

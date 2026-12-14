use no_mistakes_metrics::collect_ts_declarations;
use oxc_allocator::Allocator;
use oxc_parser::Parser;
use oxc_span::SourceType;
use std::collections::BTreeSet;
use std::path::Path;

fn collect(path: &Path, source: &str) -> Vec<String> {
    let allocator = Allocator::default();
    let source_type = SourceType::from_path(path).expect("valid TS/JS extension");
    let parsed = Parser::new(&allocator, source, source_type).parse();
    assert!(
        parsed.diagnostics.is_empty(),
        "parse errors in {}: {:?}",
        path.display(),
        parsed.diagnostics
    );
    collect_ts_declarations(&parsed.program, source)
        .into_iter()
        .map(|span| span.name)
        .collect()
}

#[test]
fn collects_distinct_accessors_namespaces_fields_and_skips_inline_callbacks() {
    let source = r#"namespace Core {
  export class Box {
    field = () => {
      return null;
    };
    get value() {
      return null;
    }
    set value(_next: unknown) {
      return;
    }
  }

  export const obj = {
    get item() {
      return null;
    },
    set item(_next: unknown) {
      return;
    },
    run() {
      return [1].map(() => null);
    },
    fnExpr: function () {
      return null;
    },
  };
}

export const firstNamed = function same() {
  return null;
};
export const secondNamed = function same() {
  return null;
};
export const castArrow = (() => null) as () => null;
export const satisfiesArrow = (() => null) satisfies () => null;
export function makeAnonymous() {
  return class {
    read = () => {
      return null;
    };
    write = () => {
      return null;
    };
    run() {
      return null;
    }
  };
}
export default class {
  run() {
    return null;
  }
}
"#;
    let names = collect(Path::new("virtual.ts"), source);
    assert_eq!(
        names,
        vec![
            "Core::Box::field",
            "Core::Box::get value",
            "Core::Box::set value",
            "Core::obj::get item",
            "Core::obj::set item",
            "Core::obj::run",
            "Core::obj::fnExpr",
            "firstNamed::same",
            "secondNamed::same",
            "castArrow",
            "satisfiesArrow",
            "makeAnonymous",
            "makeAnonymous::<class>::read",
            "makeAnonymous::<class>::write",
            "makeAnonymous::<class>::run",
            "default::run",
        ]
    );
}

#[test]
fn anonymous_class_branches_survive_unrelated_insertions_and_body_edits() {
    let siblings = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/coverage-patch/fixture/advisory-declarations/siblings");
    let names = |file: &str| {
        let path = siblings.join(file);
        let source = std::fs::read_to_string(&path).unwrap();
        collect(&path, &source)
            .into_iter()
            .filter(|name| name.ends_with("::read"))
            .collect::<Vec<_>>()
    };
    let before = names("branches.js");
    assert_eq!(before.len(), 2);
    assert_ne!(before[0], before[1]);
    assert_eq!(before, names("inserted.js"));
    let guards = names("literal-guards.js");
    assert_eq!(guards.into_iter().collect::<BTreeSet<_>>().len(), 6);
}

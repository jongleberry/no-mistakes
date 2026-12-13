use super::collect_ts_declarations;
use std::path::Path;
use std::sync::Arc;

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
    let spans = crate::ast::with_program_observed(
        Path::new("virtual.ts"),
        Arc::<str>::from(source),
        || {},
        collect_ts_declarations,
    )
    .unwrap();
    let names: Vec<&str> = spans.iter().map(|span| span.name.as_str()).collect();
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

use super::{
    export_public_name, extract_symbols, find_runtime_export, runtime_export_origin,
    runtime_star_sources, ExportOrigin, FileSymbols,
};

fn syms(src: &str) -> FileSymbols {
    extract_symbols(src, false).unwrap()
}

#[test]
fn export_public_name_normalizes_default_exports() {
    let s = syms(
        "const Foo = 1;
export default Foo;
export function Bar() {}
export { Bar as Baz };
export * from './star';
",
    );
    let names: Vec<_> = s.exports.iter().map(export_public_name).collect();
    assert_eq!(names, ["default", "Bar", "Baz", "*"]);

    let named_fn = syms("export default function Widget() {}");
    assert_eq!(export_public_name(&named_fn.exports[0]), "default");
}

#[test]
fn find_runtime_export_skips_type_only_and_star() {
    let s = syms(
        "export type { Alert } from './Alert';
export interface CardProps {}
export type Badge = { label: string };
export { Badge } from './Badge';
export * from './Tag';
",
    );
    assert!(find_runtime_export(&s, "Alert").is_none());
    assert!(find_runtime_export(&s, "CardProps").is_none());
    assert!(find_runtime_export(&s, "*").is_none());

    let badge = find_runtime_export(&s, "Badge").unwrap();
    assert!(!badge.is_type_only);
    assert_eq!(
        runtime_export_origin(&s, badge),
        Some(ExportOrigin::Named {
            source: "./Badge",
            imported: "Badge",
        })
    );
}

#[test]
fn runtime_export_origin_skips_type_only_and_local_declarations() {
    let s = syms(
        "export type { Alert } from './Alert';
export type * from './Ghost';
import type { Note } from './Note';
export { Note };
import { type Chip } from './Chip';
export { Chip };
import type { Local } from './types';
export function Local() {}
",
    );
    assert_eq!(s.exports.len(), 5, "{:?}", s.exports);
    for export in &s.exports {
        assert_eq!(
            runtime_export_origin(&s, export),
            None,
            "expected None for {export:?}"
        );
    }
}

#[test]
fn runtime_export_origin_distinguishes_named_star_and_namespace() {
    let s = syms(
        "export { A } from './a';
export { default as B } from './b';
import C from './c';
export default C;
import { D } from './d';
export { D as E };
export * from './star';
export * as NsOne from './ns-one';
import * as NsTwo from './ns-two';
export { NsTwo };
",
    );
    let origins: Vec<_> = s
        .exports
        .iter()
        .map(|export| {
            (
                export_public_name(export),
                runtime_export_origin(&s, export),
            )
        })
        .collect();
    assert_eq!(
        origins,
        [
            (
                "A",
                Some(ExportOrigin::Named {
                    source: "./a",
                    imported: "A",
                })
            ),
            (
                "B",
                Some(ExportOrigin::Named {
                    source: "./b",
                    imported: "default",
                })
            ),
            (
                "default",
                Some(ExportOrigin::Named {
                    source: "./c",
                    imported: "default",
                })
            ),
            (
                "E",
                Some(ExportOrigin::Named {
                    source: "./d",
                    imported: "D",
                })
            ),
            ("*", Some(ExportOrigin::Star { source: "./star" })),
            (
                "NsOne",
                Some(ExportOrigin::Namespace { source: "./ns-one" })
            ),
            (
                "NsTwo",
                Some(ExportOrigin::Namespace { source: "./ns-two" })
            ),
        ]
    );

    let default_ns = syms("import * as NsDefault from './ns';\nexport default NsDefault;");
    assert_eq!(
        runtime_export_origin(&default_ns, &default_ns.exports[0]),
        Some(ExportOrigin::Namespace { source: "./ns" })
    );
}

#[test]
fn runtime_star_sources_only_returns_plain_runtime_stars() {
    let s = syms(
        "export type * from './types';
export * as Ns from './ns';
export * from './a';
export { B } from './b';
export * from './c';
",
    );
    let sources: Vec<_> = runtime_star_sources(&s).collect();
    assert_eq!(sources, ["./a", "./c"]);
}

#[test]
fn find_runtime_export_keeps_same_name_value_and_skips_explicit_type_export() {
    let field = syms(
        "interface Field { label: string }
function Field() {}
export { Field };
",
    );
    let found = find_runtime_export(&field, "Field").expect("runtime export Field");
    assert!(!found.is_type_only);

    let hint = syms(
        "interface Hint { text: string }
function Hint() {}
export type { Hint };
",
    );
    assert!(find_runtime_export(&hint, "Hint").is_none());
}

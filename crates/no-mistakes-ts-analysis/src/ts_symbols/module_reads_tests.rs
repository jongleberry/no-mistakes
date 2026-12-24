use super::*;

/// Each read as `source path`, with `require` or `import` in front.
fn reads(source: &str) -> Vec<String> {
    let symbols = extract_symbols(source, true).unwrap();
    symbols
        .module_reads
        .iter()
        .map(|read| {
            let keyword = if read.is_require { "require" } else { "import" };
            format!("{keyword} {} {}", read.source, read.path.join("."))
        })
        .collect()
}

#[test]
fn members_and_patterns_are_reads_of_the_required_module() {
    assert_eq!(
        reads(
            r#"
const lib = require("./lib");
const { a, b: { c }, d = 1, [key]: e, ...rest } = lib;
rest.f();
lib?.g;
lib["h"];
lib[key].ignored;
<lib.Icon.Small />;
[lib];
"#,
        ),
        [
            "require ./lib *",
            "require ./lib Icon",
            "require ./lib Icon.Small",
            "require ./lib a",
            "require ./lib b",
            "require ./lib b.c",
            "require ./lib d",
            "require ./lib f",
            "require ./lib g",
            "require ./lib h",
        ],
    );
}

#[test]
fn a_binding_that_is_filled_later_is_read_in_every_function() {
    assert_eq!(
        reads(
            r#"
const use = () => lib.early;
let lib;
lib = require("./first");
if (test) lib = require("./second");
({ a, b: other, [key]: third } = require("./third"));
[first] = require("./fourth");
this.lib = require("./fifth");
"#,
        ),
        [
            "require ./first early",
            "require ./second early",
            "require ./third *",
            "require ./third a",
            "require ./third b",
        ],
    );
}

#[test]
fn imports_are_reads_of_their_default_name_and_namespace() {
    assert_eq!(
        reads(
            r#"
import whole, { nested } from "./lib";
import * as ns from "./ns";
whole.a;
nested.b;
ns.c;
const loaded = await import("./later");
loaded.d;
import("./then").then(({ e }) => e);
import("./then").then(function (m) { return m.f; });
import("./then").then(handler).then((value) => value.ignored);
import("./then").catch((error) => error.message);
import(name).then((value) => value.ignored);
"#,
        ),
        [
            "import ./later d",
            "import ./lib default.a",
            "import ./lib nested.b",
            "import ./ns c",
            "import ./then e",
            "import ./then f",
        ],
    );
}

#[test]
fn only_a_loader_named_require_reads_a_module() {
    assert_eq!(
        reads("const require = createRequire(import.meta.url);\nrequire(\"./lib\").a;\n"),
        ["require ./lib a"],
    );
    for ambient in ["const require: any", "function require(id: string): any"] {
        let source = format!("declare {ambient};\nrequire(\"./lib\").a;\n");
        assert_eq!(reads(&source), ["require ./lib a"], "{source}");
    }
    assert_eq!(
        reads("function require() {}\nrequire(\"./lib\").a;\n"),
        [""; 0]
    );
    assert_eq!(
        reads("const { require } = tools;\nrequire(\"./lib\").a;\n"),
        [""; 0]
    );
    assert_eq!(reads("const lib = tools;\nlib.a;\nthis.b;\n"), [""; 0]);
}
